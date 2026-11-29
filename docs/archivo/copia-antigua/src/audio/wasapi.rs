use super::buffer::AdaptiveBuffer;
use super::latency::Trace;
use super::{drift::PlaybackClock, resample::Sinc, Devices};
use crate::{
    config::{Audio, Dsp},
    dsp::{Parameters, Processor, Snapshot, RATE},
};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig, SupportedStreamConfig,
};
use ringbuf::{
    traits::{Consumer, Observer, Producer, Split},
    HeapCons, HeapProd, HeapRb,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

fn identify(device: &Device) -> Option<String> {
    device.name().ok()
}
fn is_cable_output(name: &str) -> bool {
    super::virtual_endpoint(name, true)
}
fn is_cable_input(name: &str) -> bool {
    super::virtual_endpoint(name, false)
}

fn host() -> Result<cpal::Host, String> {
    cpal::host_from_id(cpal::HostId::Wasapi).map_err(|error| error.to_string())
}

pub fn devices() -> Result<Devices, String> {
    let host = host()?;
    let inputs = host
        .input_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| identify(&device))
        .filter(|name| !is_cable_input(name))
        .collect();
    let outputs: Vec<_> = host
        .output_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| identify(&device))
        .collect();
    let (cables, monitors) = outputs.into_iter().partition(|name| is_cable_output(name));
    let default_input = host
        .default_input_device()
        .as_ref()
        .and_then(identify)
        .filter(|name| !is_cable_input(name));
    Ok(Devices {
        inputs,
        cables,
        monitors,
        default_input,
    })
}

fn unique(devices: impl Iterator<Item = Device>, name: &str) -> Result<Device, String> {
    let mut found = devices.filter(|device| identify(device).is_some_and(|item| item == name));
    let device = found
        .next()
        .ok_or_else(|| format!("Dispositivo desconectado: {name}"))?;
    if found.next().is_some() {
        return Err(format!("Windows presenta varios dispositivos llamados «{name}». Renombra uno en Configuración de sonido."));
    }
    Ok(device)
}

fn select(devices: &Devices, config: &Audio) -> Result<(Device, Device, Option<Device>), String> {
    let host = host()?;
    let input_name = if config.input.is_empty() {
        devices
            .default_input
            .as_ref()
            .or_else(|| devices.inputs.first())
            .map(String::as_str)
            .ok_or("Conecta un micrófono físico.")?
    } else {
        &config.input
    };
    let cable_name = if config.cable.is_empty() {
        devices
            .cables
            .first()
            .map(String::as_str)
            .ok_or("Instala VB-CABLE para iniciar.")?
    } else {
        &config.cable
    };
    if is_cable_input(input_name)
        || !is_cable_output(cable_name)
        || input_name.eq_ignore_ascii_case(cable_name)
    {
        return Err("La captura y la salida virtual deben usar dispositivos distintos.".into());
    }
    let input = unique(host.input_devices().map_err(|e| e.to_string())?, input_name)?;
    let output = unique(
        host.output_devices().map_err(|e| e.to_string())?,
        cable_name,
    )?;
    let monitor = if config.monitor_device.is_empty() {
        None
    } else {
        if is_cable_output(&config.monitor_device)
            || config.monitor_device.eq_ignore_ascii_case(input_name)
        {
            return Err("Selecciona audífonos distintos del micrófono y del cable virtual.".into());
        }
        Some(unique(
            host.output_devices().map_err(|e| e.to_string())?,
            &config.monitor_device,
        )?)
    };
    Ok((input, output, monitor))
}

fn select_probe(
    devices: &Devices,
    config: &Audio,
) -> Result<(Device, Device), String> {
    let host = host()?;
    let input_name = if config.input.is_empty() {
        devices
            .default_input
            .as_ref()
            .or_else(|| devices.inputs.first())
            .map(String::as_str)
            .ok_or("Conecta un micrófono físico para medir la latencia.")?
    } else {
        &config.input
    };
    let input = unique(host.input_devices().map_err(|e| e.to_string())?, input_name)?;
    let output_name = config
        .monitor_device
        .clone()
        .or_else(|| {
            host.default_output_device()
                .as_ref()
                .and_then(identify)
        })
        .or_else(|| {
            host.output_devices()
                .ok()
                .and_then(|mut devices| devices.next())
                .as_ref()
                .and_then(identify)
        })
        .ok_or("Conecta una salida de audio para medir la latencia.")?;
    if output_name.eq_ignore_ascii_case(input_name) {
        return Err("La salida predeterminada no puede ser el mismo micrófono.".into());
    }
    let output = unique(
        host.output_devices().map_err(|e| e.to_string())?,
        &output_name,
    )?;
    Ok((input, output))
}

#[derive(Default)]
struct Counters {
    target_ms: AtomicU32,
    capture_over: AtomicU64,
    cable_over: AtomicU64,
    monitor_over: AtomicU64,
    cable_under: AtomicU64,
    monitor_under: AtomicU64,
    capture_empty: AtomicU64,
    capture_delay_us: AtomicU64,
    cable_delay_us: AtomicU64,
    capture_period_us: AtomicU64,
    output_period_us: AtomicU64,
    ring_us: AtomicU64,
    dsp_us: AtomicU64,
    cable_fill_us: AtomicU64,
    playback_fill_us: AtomicU64,
    total_us: AtomicU64,
    trace: Option<Arc<Trace>>,
}

struct Capture {
    counters: Arc<Counters>,
    channel_levels: Box<[f32]>,
    selected_channel: usize,
    rate: u32,
    channels: usize,
    credit: u32,
    filter: Sinc,
    raw: HeapProd<f32>,
    clipped: Arc<AtomicBool>,
    last_callback: Option<Instant>,
}

impl Capture {
    fn record<T: SizedSample>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        let mut clipped = false;
        for frame in data.chunks_exact(self.channels) {
            let mut total = 0.0;
            let mut strongest = self.selected_channel;
            for (index, value) in frame.iter().enumerate() {
                let sample = value.to_sample::<f32>();
                let sample = if sample.is_finite() { sample } else { 0.0 };
                clipped |= sample.abs() >= 0.9999;
                total += sample;
                if let Some(level) = self.channel_levels.get_mut(index) {
                    *level += (sample.abs() - *level) * 0.002;
                    if self.channel_levels[index] > self.channel_levels[strongest] * 1.12 {
                        strongest = index;
                    }
                }
            }
            self.selected_channel = strongest;
            let mono = if self.channel_levels.is_empty() {
                total / self.channels as f32
            } else {
                let sample = frame[strongest].to_sample::<f32>();
                if sample.is_finite() {
                    sample
                } else {
                    0.0
                }
            }
            .clamp(-1.0, 1.0);
            if self.rate == RATE {
                if self.raw.try_push(mono).is_err() {
                    self.counters.capture_over.fetch_add(1, Relaxed);
                }
                continue;
            }
            self.filter.put(mono);
            self.credit += RATE;
            while self.credit >= self.rate {
                self.credit -= self.rate;
                let sample = self.filter.get(f64::from(self.credit) / f64::from(RATE));
                if self.raw.try_push(sample).is_err() {
                    self.counters.capture_over.fetch_add(1, Relaxed);
                }
            }
        }
        if clipped {
            self.clipped.store(true, Relaxed);
        }
        let ring = (self.raw.occupied_len() as u64 * 1_000_000 / u64::from(RATE)) as u32;
        self.counters.ring_us.store(u64::from(ring), Relaxed);
        if let Some(trace) = &self.counters.trace {
            trace.ring(ring);
        }
    }
}

struct WorkerQueues {
    raw: HeapCons<f32>,
    cable: HeapProd<f32>,
    monitor: Option<HeapProd<f32>>,
    visual: HeapProd<Snapshot>,
    trace: Option<Arc<Trace>>,
}

struct DspWorker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl DspWorker {
    fn start(
        dsp: Dsp,
        params: Arc<Parameters>,
        queues: WorkerQueues,
        clipped: Arc<AtomicBool>,
        counters: Arc<Counters>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let (ready, initialized) = std::sync::mpsc::sync_channel(0);
        let thread = thread::Builder::new()
            .name("MicForge DSP".into())
            .spawn(move || {
                let WorkerQueues {
                    mut raw,
                    mut cable,
                    mut monitor,
                    mut visual,
                    trace,
                } = queues;
                // easyfft uses thread-local plans and scratch buffers. Warm them
                // here, on the DSP thread, before WASAPI starts.
                let mut processor = Processor::new(dsp);
                let _priority = super::priority::Priority::acquire();
                if ready.send(()).is_err() {
                    return;
                }
                let mut block = [0.0; 256];
                let mut empty = 0;
                let mut gap_since = Instant::now();
                let mut gap_reported = true;
                while !stopping.load(Relaxed) {
                    let count = raw.pop_slice(&mut block);
                    if count == 0 {
                        if !gap_reported && gap_since.elapsed() >= Duration::from_millis(20) {
                            counters.capture_empty.fetch_add(1, Relaxed);
                            gap_reported = true;
                        }
                        empty = (empty + 1).min(4);
                        thread::sleep(Duration::from_micros(250 * empty));
                        continue;
                    }
                    empty = 0;
                    gap_since = Instant::now();
                    gap_reported = false;
                    let started = Instant::now();
                    for &sample in &block[..count] {
                        if let Some(mut frame) = processor.push(sample, &params, |value| {
                            if cable.try_push(value).is_err() {
                                counters.cable_over.fetch_add(1, Relaxed);
                            }
                            if let Some(monitor) = &mut monitor {
                                if monitor.try_push(value).is_err() {
                                    counters.monitor_over.fetch_add(1, Relaxed);
                                }
                            }
                        }) {
                            frame.clipped |= clipped.swap(false, Relaxed);
                            let _ = visual.try_push(frame);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let worker = Self {
            stop,
            thread: Some(thread),
        };
        initialized.recv().map_err(|e| e.to_string())?;
        Ok(worker)
    }
}

impl Drop for DspWorker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Playback {
    counters: Arc<Counters>,
    queue: HeapCons<f32>,
    channels: usize,
    filter: Sinc,
    phase: f64,
    clock: PlaybackClock,
    primed: bool,
    // The physical mic and the cable/headphones do not share a clock.
    target: usize,
    gate: f32,
    last: f32,
    audition: bool,
    params: Arc<Parameters>,
    last_callback: Option<Instant>,
}

impl Playback {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
        let now = Instant::now();
        if let Some(previous) = self.last_callback.replace(now) {
            let period = now.duration_since(previous).as_micros() as u32;
            self.counters
                .output_period_us
                .store(u64::from(period), Relaxed);
            if let Some(trace) = &self.counters.trace {
                trace.output_period(period);
            }
        }
        let wanted = !self.audition || self.params.monitor.load(Relaxed);
        let ceiling = if self.params.limiter_enabled() {
            self.params.ceiling()
        } else {
            1.0
        };
        if !self.audition {
            self.target = (RATE * self.counters.target_ms.load(Relaxed) / 1000) as usize;
            self.clock.set_target(self.target);
        }
        let occupancy = self.queue.occupied_len();
        let fill = (occupancy as u64 * 1_000_000 / u64::from(RATE)) as u32;
        self.counters
            .playback_fill_us
            .store(u64::from(fill), Relaxed);
        if let Some(trace) = &self.counters.trace {
            trace.playback_fill(fill);
        }
        if !self.primed && occupancy >= self.target {
            self.primed = true;
            self.phase = 1.0;
            self.filter.reset();
        }
        let step = self.clock.step(occupancy);
        for frame in data.chunks_mut(self.channels) {
            while self.primed && self.phase >= 1.0 {
                if let Some(next) = self.queue.try_pop() {
                    self.filter.put(next);
                    self.phase -= 1.0;
                } else {
                    self.primed = false;
                    let counter = if self.audition {
                        &self.counters.monitor_under
                    } else {
                        &self.counters.cable_under
                    };
                    counter.fetch_add(1, Relaxed);
                }
            }
            let target_gate = if wanted && self.primed { 1.0 } else { 0.0 };
            self.gate += (target_gate - self.gate) * 0.02;
            if self.primed {
                self.last = self.filter.get(1.0 - self.phase);
                self.phase += step;
            }
            frame.fill(T::from_sample(
                (self.last * self.gate).clamp(-ceiling, ceiling),
            ));
        }
        if !self.audition {
            let total = self.counters.capture_delay_us.load(Relaxed)
                + self.counters.ring_us.load(Relaxed)
                + self.counters.cable_fill_us.load(Relaxed)
                + self.counters.cable_delay_us.load(Relaxed);
            let total = total.min(u64::from(u32::MAX)) as u32;
            self.counters.total_us.store(u64::from(total), Relaxed);
            if let Some(trace) = &self.counters.trace {
                trace.total(total);
            }
        }
    }
}

fn validate(config: &SupportedStreamConfig) -> Result<(), String> {
    if config.channels() == 0 || !(8_000..=384_000).contains(&config.sample_rate().0) {
        return Err("Formato de audio fuera del intervalo de 8–384 kHz.".into());
    }
    Ok(())
}

fn build_input<T>(
    device: &Device,
    config: &StreamConfig,
    mut capture: Capture,
    error: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], info| {
                let now = Instant::now();
                if let Some(previous) = capture.last_callback.replace(now) {
                    let period = now.duration_since(previous).as_micros() as u32;
                    capture
                        .counters
                        .capture_period_us
                        .store(u64::from(period), Relaxed);
                    if let Some(trace) = &capture.counters.trace {
                        trace.capture_period(period);
                    }
                }
                let t = info.timestamp();
                if let Some(delay) = t.callback.duration_since(&t.capture) {
                    let delay = delay.as_micros() as u32;
                    capture
                        .counters
                        .capture_delay_us
                        .store(u64::from(delay), Relaxed);
                    if let Some(trace) = &capture.counters.trace {
                        trace.capture_delay(delay);
                    }
                }
                capture.record(data);
            },
            move |_| error.store(true, Relaxed),
            None,
        )
        .map_err(|e| e.to_string())
}

fn build_output<T>(
    device: &Device,
    config: &StreamConfig,
    mut playback: Playback,
    error: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    device
        .build_output_stream(
            config,
            move |data: &mut [T], info| {
                if !playback.audition {
                    let t = info.timestamp();
                    if let Some(delay) = t.playback.duration_since(&t.callback) {
                        playback
                            .counters
                            .cable_delay_us
                            .store(delay.as_micros() as u64, Relaxed);
                    }
                }
                playback.fill(data);
            },
            move |_| error.store(true, Relaxed),
            None,
        )
        .map_err(|e| e.to_string())
}

macro_rules! format_stream {
    ($format:expr, $builder:ident, $device:expr, $config:expr, $state:expr, $error:expr) => {
        match $format {
            SampleFormat::F32 => $builder::<f32>($device, &$config, $state, $error),
            SampleFormat::F64 => $builder::<f64>($device, &$config, $state, $error),
            SampleFormat::I8 => $builder::<i8>($device, &$config, $state, $error),
            SampleFormat::I16 => $builder::<i16>($device, &$config, $state, $error),
            SampleFormat::I24 => $builder::<cpal::I24>($device, &$config, $state, $error),
            SampleFormat::I32 => $builder::<i32>($device, &$config, $state, $error),
            SampleFormat::I64 => $builder::<i64>($device, &$config, $state, $error),
            SampleFormat::U8 => $builder::<u8>($device, &$config, $state, $error),
            SampleFormat::U16 => $builder::<u16>($device, &$config, $state, $error),
            SampleFormat::U32 => $builder::<u32>($device, &$config, $state, $error),
            SampleFormat::U64 => $builder::<u64>($device, &$config, $state, $error),
            other => Err(format!("Formato WASAPI no compatible: {other:?}")),
        }
    };
}

fn playback(
    device: &Device,
    audition: bool,
    target_ms: u32,
    params: Arc<Parameters>,
    error: Arc<AtomicBool>,
    counters: Arc<Counters>,
) -> Result<(Stream, HeapProd<f32>), String> {
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    validate(&supported)?;
    let rate = supported.sample_rate().0;
    let (producer, queue) = HeapRb::<f32>::new((RATE / 5) as usize).split();
    let target = (RATE * target_ms / 1000) as usize;
    let playback = Playback {
        counters,
        queue,
        channels: supported.channels() as usize,
        filter: Sinc::new(RATE, rate),
        phase: 0.0,
        clock: PlaybackClock::new(RATE, rate, target),
        primed: false,
        target,
        gate: 0.0,
        last: 0.0,
        audition,
        params,
        last_callback: None,
    };
    let stream = format_stream!(
        supported.sample_format(),
        build_output,
        device,
        supported.config(),
        playback,
        error
    )?;
    Ok((stream, producer))
}

pub struct Engine {
    growth: AdaptiveBuffer,
    started: Instant,
    counters: Arc<Counters>,
    _streams: (Stream, Stream, Option<Stream>),
    _worker: DspWorker,
    visual: HeapCons<Snapshot>,
    error: Arc<AtomicBool>,
    trace: Option<Arc<Trace>>,
}

impl Engine {
    pub fn start(settings: &Audio, dsp: &Dsp, params: Arc<Parameters>) -> Result<Self, String> {
        Self::start_impl(settings, dsp, params, None, false)
    }

    /// Igual que `start`, pero usa la salida predeterminada de Windows (no exige
    /// VB-CABLE) y comparte una traza de latencia con quien la solicite.
    pub fn start_probe(
        settings: &Audio,
        dsp: &Dsp,
        params: Arc<Parameters>,
    ) -> Result<Self, String> {
        let trace = Arc::new(Trace::new());
        Self::start_impl(settings, dsp, params, Some(trace), true)
    }

    fn start_impl(
        settings: &Audio,
        dsp: &Dsp,
        params: Arc<Parameters>,
        trace: Option<Arc<Trace>>,
        probe: bool,
    ) -> Result<Self, String> {
        let (input, output, monitor) = if probe {
            let (input, output) = select_probe(&devices()?, settings)?;
            (input, output, None)
        } else {
            select(&devices()?, settings)?
        };
        let error = Arc::new(AtomicBool::new(false));
        let counters = Arc::new(Counters {
            trace: trace.clone(),
            ..Counters::default()
        });
        let supported = input.default_input_config().map_err(|e| e.to_string())?;
        validate(&supported)?;
        let rate = supported.sample_rate().0;
        let target_ms = settings.playback_buffer_ms.clamp(10, 100);
        counters.target_ms.store(target_ms, Relaxed);
        let (out_stream, cable) = playback(
            &output,
            false,
            target_ms,
            params.clone(),
            error.clone(),
            counters.clone(),
        )?;
        let (monitor_stream, monitor) = match monitor {
            Some(device) => {
                let (stream, queue) = playback(
                    &device,
                    true,
                    target_ms,
                    params.clone(),
                    error.clone(),
                    counters.clone(),
                )?;
                (Some(stream), Some(queue))
            }
            None => (None, None),
        };
        let (visual_producer, visual) = HeapRb::<Snapshot>::new(24).split();
        let clipped = Arc::new(AtomicBool::new(false));
        let (producer, consumer) = HeapRb::<f32>::new((RATE / 5) as usize).split();
        let capture = Capture {
            counters: counters.clone(),
            channel_levels: if settings.strongest_channel {
                vec![0.0; supported.channels() as usize].into_boxed_slice()
            } else {
                Box::default()
            },
            selected_channel: 0,
            rate,
            channels: supported.channels() as usize,
            credit: 0,
            filter: Sinc::new(rate, RATE),
            raw: producer,
            clipped: clipped.clone(),
            last_callback: None,
        };
        let worker = DspWorker::start(
            dsp.clone(),
            params,
            WorkerQueues {
                raw: consumer,
                cable,
                monitor,
                visual: visual_producer,
                trace: trace.clone(),
            },
            clipped,
            counters.clone(),
        )?;
        let in_stream = format_stream!(
            supported.sample_format(),
            build_input,
            &input,
            supported.config(),
            capture,
            error.clone()
        )?;
        out_stream.play().map_err(|e| e.to_string())?;
        if let Some(stream) = &monitor_stream {
            stream.play().map_err(|e| e.to_string())?;
        }
        in_stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            growth: AdaptiveBuffer::new(target_ms),
            started: Instant::now(),
            counters,
            _streams: (in_stream, out_stream, monitor_stream),
            _worker: worker,
            visual,
            error,
            trace,
        })
    }

    pub fn trace(&self) -> Option<&Arc<Trace>> {
        self.trace.as_ref()
    }

    pub fn latency_counters(&self) -> String {
        let c = &self.counters;
        format!(
            "Contadores · capture_empty {} · cable_over {} · monitor_over {} · underruns {}",
            c.capture_empty.load(Relaxed),
            c.cable_over.load(Relaxed),
            c.monitor_over.load(Relaxed),
            c.cable_under.load(Relaxed) + c.monitor_under.load(Relaxed)
        )
    }

    pub fn wasapi_latency_ms(&self) -> f32 {
        (self.counters.capture_delay_us.load(Relaxed) + self.counters.cable_delay_us.load(Relaxed))
            as f32
            / 1000.0
    }

    pub fn adapt_buffer(&mut self) -> Option<u32> {
        let next = self.growth.observe(
            self.started.elapsed(),
            self.counters.cable_under.load(Relaxed),
        )?;
        self.counters.target_ms.store(next, Relaxed);
        Some(next)
    }

    pub fn queue_diagnostics(&self) -> String {
        let c = &self.counters;
        format!(
            " · Colchón {} ms · Capt. descartes {} / pausas {} · Cable {}↓/{}↑ · Monitor {}↓/{}↑",
            c.target_ms.load(Relaxed),
            c.capture_over.load(Relaxed),
            c.capture_empty.load(Relaxed),
            c.cable_under.load(Relaxed),
            c.cable_over.load(Relaxed),
            c.monitor_under.load(Relaxed),
            c.monitor_over.load(Relaxed)
        )
    }

    pub fn failed(&self) -> bool {
        self.error.load(Relaxed)
    }

    pub fn latest(&mut self) -> Option<Snapshot> {
        let mut latest: Option<Snapshot> = None;
        while let Some(mut sample) = self.visual.try_pop() {
            if let Some(old) = latest {
                sample.clipped |= old.clipped;
                sample.input_db = sample.input_db.max(old.input_db);
                sample.output_db = sample.output_db.max(old.output_db);
            }
            latest = Some(sample);
        }
        latest
    }

    pub fn discard_visual(&mut self) {
        while self.visual.try_pop().is_some() {}
    }
}
