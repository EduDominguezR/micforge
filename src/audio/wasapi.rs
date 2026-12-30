use super::buffer::AdaptiveBuffer;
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
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering, Ordering::Relaxed},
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
    let mut inputs = Vec::new();
    let mut captures = Vec::new();
    for name in host
        .input_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| identify(&device))
    {
        if is_cable_input(&name) {
            captures.push(name);
        } else {
            inputs.push(name);
        }
    }
    let outputs: Vec<_> = host
        .output_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| identify(&device))
        .collect();
    let (mut cables, mut monitors): (Vec<_>, Vec<_>) =
        outputs.into_iter().partition(|name| is_cable_output(name));
    let default_input = host
        .default_input_device()
        .as_ref()
        .and_then(identify)
        .filter(|name| !is_cable_input(name));
    for list in [&mut inputs, &mut captures, &mut cables, &mut monitors] {
        list.sort();
    }
    Ok(Devices {
        inputs,
        cables,
        captures,
        monitors,
        default_input,
    })
}

pub fn default_output_name() -> Option<String> {
    let host = host().ok()?;
    host.default_output_device()
        .and_then(|device| identify(&device))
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
            .ok_or("Selecciona una salida válida para iniciar.")?
    } else {
        &config.cable
    };
    if is_cable_input(input_name) || input_name.eq_ignore_ascii_case(cable_name) {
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
            || config.monitor_device.eq_ignore_ascii_case(cable_name)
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
    }
}

struct WorkerQueues {
    raw: HeapCons<f32>,
    cable: HeapProd<f32>,
    monitor: Option<HeapProd<f32>>,
    visual: HeapProd<Snapshot>,
}

struct DspWorker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

/// Contador global de workers abandonados (join > 2 s): visible en
/// diagnósticos para detectar acumulación de hilos colgados (F5).
static ABANDONED_WORKERS: AtomicU64 = AtomicU64::new(0);

fn abandoned_workers() -> u64 {
    ABANDONED_WORKERS.load(Relaxed)
}

fn stop_worker_thread(thread: JoinHandle<()>, timeout: Duration) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        System::Threading::WaitForSingleObject,
    };

    let millis = timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
    // JoinHandle mantiene abierto el handle hasta terminar la espera.
    let result = unsafe { WaitForSingleObject(HANDLE(thread.as_raw_handle() as isize), millis) };
    if result == WAIT_OBJECT_0 {
        let _ = thread.join();
        return true;
    }
    ABANDONED_WORKERS.fetch_add(1, Relaxed);
    crate::diagnostics::log_static("DSP worker: espera agotada o fallida; se abandona el join");
    false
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
                } = queues;
                // easyfft uses thread-local plans and scratch buffers. Warm them
                // here, on the DSP thread, before WASAPI starts.
                let mut processor = Processor::new(dsp);
                // Bug A fix: sincronizar mute_gain con el átomo antes del primer frame,
                // para evitar fuga de audio si se reinicia el motor estando silenciado.
                processor.sync_mute(&params);
                let _priority = super::priority::Priority::acquire();
                if ready.send(()).is_err() {
                    return;
                }
                let mut block = [0.0; 256];
                let mut empty = 0;
                let mut gap_since = Instant::now();
                let mut gap_reported = true;
                while !stopping.load(Ordering::Acquire) {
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
        // Release para que el bucle lo observe sin demora artificial; el
        // bucle duerme como máximo ~1 ms entre comprobaciones.
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = stop_worker_thread(thread, Duration::from_secs(2));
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
}

impl Playback {
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T]) {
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
                let t = info.timestamp();
                if let Some(delay) = t.callback.duration_since(&t.capture) {
                    capture
                        .counters
                        .capture_delay_us
                        .store(delay.as_micros() as u64, Relaxed);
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

/// Highest absolute sample seen while listening to `name` for `duration`.
pub fn probe_capture(
    name: &str,
    duration: Duration,
    cancelled: &AtomicBool,
) -> Result<f32, String> {
    let host = host()?;
    let device = unique(host.input_devices().map_err(|e| e.to_string())?, name)?;
    let supported = device.default_input_config().map_err(|e| e.to_string())?;
    validate(&supported)?;
    let peak = Arc::new(AtomicU32::new(0f32.to_bits()));
    let error = Arc::new(AtomicBool::new(false));
    let stream = format_stream!(
        supported.sample_format(),
        build_probe,
        &device,
        supported.config(),
        peak.clone(),
        error.clone()
    )?;
    stream.play().map_err(|e| e.to_string())?;
    let start = Instant::now();
    while start.elapsed() < duration && !error.load(Relaxed) && !cancelled.load(Relaxed) {
        thread::sleep(Duration::from_millis(50));
    }
    drop(stream);
    if error.load(Relaxed) {
        return Err("La captura del cable falló durante la prueba.".into());
    }
    Ok(f32::from_bits(peak.load(Relaxed)))
}

fn build_probe<T>(
    device: &Device,
    config: &StreamConfig,
    peak: Arc<AtomicU32>,
    error: Arc<AtomicBool>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                let mut local = 0f32;
                for value in data {
                    let sample = value.to_sample::<f32>();
                    if sample.is_finite() {
                        local = local.max(sample.abs());
                    }
                }
                if local > 0.0 {
                    peak.fetch_max(local.to_bits(), Relaxed);
                }
            },
            move |_| error.store(true, Relaxed),
            None,
        )
        .map_err(|e| e.to_string())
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
}

impl Engine {
    pub fn start(settings: &Audio, dsp: &Dsp, params: Arc<Parameters>) -> Result<Self, String> {
        let (input, output, monitor) = select(&devices()?, settings)?;
        let error = Arc::new(AtomicBool::new(false));
        let counters = Arc::new(Counters::default());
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
        };
        let worker = DspWorker::start(
            dsp.clone(),
            params,
            WorkerQueues {
                raw: consumer,
                cable,
                monitor,
                visual: visual_producer,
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
        })
    }

    pub fn wasapi_latency_ms(&self) -> f32 {
        (self.counters.capture_delay_us.load(Relaxed) + self.counters.cable_delay_us.load(Relaxed))
            as f32
            / 1000.0
    }

    pub(crate) fn adapt_buffer(&mut self) -> Option<super::buffer::Change> {
        let change = self.growth.observe(
            self.started.elapsed(),
            self.counters.cable_under.load(Relaxed),
        )?;
        self.counters
            .target_ms
            .store(self.growth.target_ms(), Relaxed);
        Some(change)
    }

    pub fn buffer_ms(&self) -> u32 {
        self.counters.target_ms.load(Relaxed)
    }

    pub fn queue_diagnostics(&self) -> String {
        let c = &self.counters;
        format!(
            " · Colchón {} ms · Capt. descartes {} / pausas {} · Cable {}↓/{}↑ · Monitor {}↓/{}↑ · Workers abandonados {}",
            c.target_ms.load(Relaxed),
            c.capture_over.load(Relaxed),
            c.capture_empty.load(Relaxed),
            c.cable_under.load(Relaxed),
            c.cable_over.load(Relaxed),
            c.monitor_under.load(Relaxed),
            c.monitor_over.load(Relaxed),
            abandoned_workers()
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

#[cfg(test)]
mod worker_tests {
    use super::*;

    /// F5: un worker dócil termina dentro del límite y no se abandona.
    #[test]
    fn stop_worker_termina_a_tiempo() {
        let before = abandoned_workers();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = thread::spawn(move || {
            while !flag.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(1));
            }
        });
        stop.store(true, Ordering::Release);
        assert!(stop_worker_thread(handle, Duration::from_secs(2)));
        assert_eq!(abandoned_workers(), before);
    }

    /// F5: un worker que nunca sale se abandona tras el límite (200 ms en
    /// la prueba) y el contador sube exactamente uno.
    #[test]
    fn stop_worker_abandona_si_no_termina() {
        let before = abandoned_workers();
        let handle = thread::spawn(|| {
            thread::sleep(Duration::from_secs(30));
        });
        assert!(!stop_worker_thread(handle, Duration::from_millis(200)));
        assert_eq!(abandoned_workers(), before + 1);
    }

    /// F5: 200 ciclos rápidos de arranque/parada sin fuga de hilos vivos
    /// (cada uno termina; la prueba tarda < 2 s).
    #[test]
    fn ciclos_rapidos_sin_abandonos() {
        let before = abandoned_workers();
        for _ in 0..200 {
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            let handle = thread::spawn(move || {
                while !flag.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_micros(100));
                }
            });
            stop.store(true, Ordering::Release);
            assert!(stop_worker_thread(handle, Duration::from_secs(2)));
        }
        assert_eq!(abandoned_workers(), before);
    }
}
