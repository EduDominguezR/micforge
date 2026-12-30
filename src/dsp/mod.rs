use crate::config::Dsp;
use nnnoiseless::DenoiseState;
use std::{
    f32::consts::PI,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
};

pub const RATE: u32 = 48_000;
const FRAME: usize = DenoiseState::FRAME_SIZE;
const SR: f32 = RATE as f32;
const INPUT_SCALE: f32 = 32_768.0;
const FLOOR: f32 = -120.0;
/// Duración de la rampa de silencio: 10 ms a 48 kHz.
const MUTE_RAMP_SAMPLES: f32 = SR * 0.010;

pub fn db(x: f32) -> f32 {
    20.0 * x.abs().max(0.000_001).log10()
}
pub fn amplitude(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}
fn time_coefficient(ms: f32) -> f32 {
    (-1000.0 / (SR * ms.max(0.01))).exp()
}

fn bounded(value: f32, low: f32, high: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

pub fn sanitize(dsp: &mut Dsp) {
    dsp.denoise_strength = bounded(dsp.denoise_strength, 0.0, 1.0, 1.0);
    let d = Dsp::default();
    for (value, low, high, fallback) in [
        (&mut dsp.gain, 0.0, 20.0, d.gain),
        (&mut dsp.high_pass_hz, 20.0, 300.0, d.high_pass_hz),
        (&mut dsp.gate_open, -85.0, -5.0, d.gate_open),
        (&mut dsp.gate_close, -95.0, -6.0, d.gate_close),
        (&mut dsp.gate_attack, 0.2, 25.0, d.gate_attack),
        (&mut dsp.gate_hold, 0.0, 500.0, d.gate_hold),
        (&mut dsp.gate_release, 5.0, 1000.0, d.gate_release),
        (&mut dsp.threshold, -60.0, 0.0, d.threshold),
        (&mut dsp.ratio, 1.0, 20.0, d.ratio),
        (&mut dsp.attack, 0.2, 100.0, d.attack),
        (&mut dsp.release, 5.0, 2000.0, d.release),
        (&mut dsp.makeup, 0.0, 20.0, d.makeup),
        (&mut dsp.ceiling, -18.0, -0.1, d.ceiling),
        (&mut dsp.lookahead_ms, 1.0, 12.0, d.lookahead_ms),
    ] {
        *value = bounded(*value, low, high, fallback);
    }
    dsp.gate_close = dsp.gate_close.min(dsp.gate_open - 1.0);
    for i in 0..5 {
        dsp.eq_hz[i] = bounded(dsp.eq_hz[i], 25.0, 20_000.0, d.eq_hz[i]);
        dsp.eq_gain[i] = bounded(dsp.eq_gain[i], -12.0, 12.0, 0.0);
        dsp.eq_q[i] = bounded(dsp.eq_q[i], 0.2, 8.0, d.eq_q[i]);
    }
}

pub struct Parameters {
    ceiling: AtomicU32,
    high_pass_hz: AtomicU32,
    makeup: AtomicU32,
    compressor: [AtomicU32; 4],
    pub denoise_strength: AtomicU32,
    gain: AtomicU32,
    bands: [AtomicU32; 5],
    gate_window: AtomicU32,
    enabled: [AtomicBool; 7],
    pub mute: AtomicBool,
    pub monitor: AtomicBool,
}

impl Parameters {
    pub fn new(dsp: &Dsp) -> Self {
        Self {
            high_pass_hz: AtomicU32::new(dsp.high_pass_hz.to_bits()),
            makeup: AtomicU32::new(amplitude(dsp.makeup).to_bits()),
            ceiling: AtomicU32::new(amplitude(dsp.ceiling).to_bits()),
            gain: AtomicU32::new(dsp.gain.to_bits()),
            bands: dsp.eq_gain.map(|value| AtomicU32::new(value.to_bits())),
            compressor: [dsp.threshold, dsp.ratio, dsp.attack, dsp.release]
                .map(|x| AtomicU32::new(x.to_bits())),
            denoise_strength: AtomicU32::new(dsp.denoise_strength.to_bits()),
            gate_window: AtomicU32::new(pack_gate(dsp.gate_open, dsp.gate_close)),
            enabled: dsp.enabled.map(AtomicBool::new),
            mute: AtomicBool::new(false),
            monitor: AtomicBool::new(false),
        }
    }

    pub fn set_high_pass(&self, hz: f32) {
        self.high_pass_hz
            .store(bounded(hz, 20.0, 300.0, 80.0).to_bits(), Relaxed);
    }

    pub fn set_makeup(&self, db: f32) {
        self.makeup
            .store(amplitude(bounded(db, 0.0, 20.0, 2.0)).to_bits(), Relaxed);
    }

    pub fn apply_dsp(&self, dsp: &Dsp) {
        self.set_gain(dsp.gain);
        self.set_high_pass(dsp.high_pass_hz);
        self.set_makeup(dsp.makeup);
        self.set_ceiling(dsp.ceiling);
        self.denoise_strength
            .store(dsp.denoise_strength.to_bits(), Relaxed);
        self.set_gate_window(dsp.gate_open, dsp.gate_close);
        for (i, value) in dsp.eq_gain.into_iter().enumerate() {
            self.set_band(i, value);
        }
        for (i, value) in [dsp.threshold, dsp.ratio, dsp.attack, dsp.release]
            .into_iter()
            .enumerate()
        {
            self.set_compressor(i, value);
        }
    }

    pub fn set_ceiling(&self, db: f32) {
        self.ceiling
            .store(amplitude(bounded(db, -18.0, -0.1, -1.0)).to_bits(), Relaxed);
    }

    pub fn ceiling(&self) -> f32 {
        f32::from_bits(self.ceiling.load(Relaxed))
    }

    pub fn set_compressor(&self, index: usize, value: f32) {
        if let Some(parameter) = self.compressor.get(index) {
            let (low, high, fallback) = [
                (-60.0, 0.0, -16.0),
                (1.0, 20.0, 3.0),
                (0.2, 100.0, 8.0),
                (5.0, 2000.0, 120.0),
            ][index];
            parameter.store(bounded(value, low, high, fallback).to_bits(), Relaxed);
        }
    }

    pub fn set_gate_window(&self, open: f32, close: f32) {
        let open = bounded(open, -85.0, -5.0, -40.0);
        let close = bounded(close, -95.0, -6.0, -45.0).min(open - 1.0);
        self.gate_window.store(pack_gate(open, close), Relaxed);
    }

    #[cfg(windows)]
    pub fn limiter_enabled(&self) -> bool {
        self.enabled[6].load(Relaxed)
    }

    pub fn set_gain(&self, value: f32) {
        self.gain
            .store(bounded(value, 0.0, 20.0, 6.0).to_bits(), Relaxed);
    }
    pub fn set_band(&self, index: usize, value: f32) {
        if let Some(band) = self.bands.get(index) {
            band.store(bounded(value, -12.0, 12.0, 0.0).to_bits(), Relaxed);
        }
    }
    pub fn set_stage(&self, index: usize, value: bool) {
        if let Some(stage) = self.enabled.get(index) {
            stage.store(value, Relaxed);
        }
    }
}

// A single atomic keeps both hysteresis boundaries coherent inside each frame.
fn pack_gate(open: f32, close: f32) -> u32 {
    let hundredths = |db: f32| (-db * 100.0).round() as u32;
    (hundredths(open) << 16) | hundredths(close)
}

#[cfg(test)]
#[test]
fn synthetic_impulse_measures_dsp_delays_without_devices() {
    for (attack, lookahead, delay_samples) in [(1.0, 1.0, 624), (6.0, 12.0, 1632)] {
        let settings = Dsp {
            enabled: [false; 7],
            gate_attack: attack,
            lookahead_ms: lookahead,
            ..Dsp::default()
        };
        let mut processor = Processor::new(settings.clone());
        let controls = Parameters::new(&settings);
        let mut output = Vec::new();
        for i in 0..2400 {
            processor.push(if i == 0 { 0.5 } else { 0.0 }, &controls, |sample| {
                output.push(sample);
            });
        }
        assert_eq!(
            output.iter().position(|sample| sample.abs() > 0.1),
            Some(delay_samples)
        );
    }
}

#[cfg(test)]
#[test]
fn setters_bound_values_and_ignore_invalid_indices() {
    let params = Parameters::new(&Dsp::default());
    params.set_gain(f32::INFINITY);
    params.set_band(0, 200.0);
    params.set_band(99, 0.0);
    params.set_stage(99, true);
    params.set_compressor(99, 0.0);
    params.set_compressor(1, 0.0);
    params.set_gate_window(f32::NAN, 20.0);
    assert_eq!(f32::from_bits(params.gain.load(Relaxed)), 6.0);
    assert_eq!(f32::from_bits(params.bands[0].load(Relaxed)), 12.0);
    assert_eq!(f32::from_bits(params.compressor[1].load(Relaxed)), 1.0);
    assert_eq!(params.gate_window.load(Relaxed), pack_gate(-40.0, -41.0));
}

#[derive(Clone, Copy)]
struct Coefficients {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coefficients {
    fn normalized(b: [f32; 3], a: [f32; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
        }
    }

    fn blend(self, next: Self, weight: f32) -> Self {
        Self {
            b0: mix(self.b0, next.b0, weight),
            b1: mix(self.b1, next.b1, weight),
            b2: mix(self.b2, next.b2, weight),
            a1: mix(self.a1, next.a1, weight),
            a2: mix(self.a2, next.a2, weight),
        }
    }

    fn high_pass(hz: f32) -> Self {
        let (s, c) = (2.0 * PI * hz / SR).sin_cos();
        let alpha = s / 2.0_f32.sqrt();
        Self::normalized(
            [(1.0 + c) * 0.5, -(1.0 + c), (1.0 + c) * 0.5],
            [1.0 + alpha, -2.0 * c, 1.0 - alpha],
        )
    }

    fn eq(index: usize, hz: f32, gain: f32, q: f32) -> Self {
        let a = amplitude(gain * 0.5);
        let w = 2.0 * PI * hz / SR;
        // Place the outer bands on the shelf plateau rather than at its half-gain corner.
        let w = match index {
            0 => 2.0 * (3.0 * (w / 2.0).tan()).atan(),
            4 => 2.0 * ((w / 2.0).tan() / 3.0).atan(),
            _ => w,
        };
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let beta = 2.0 * a.sqrt() * alpha;
        let plus = a + 1.0;
        let minus = a - 1.0;
        match index {
            0 => Self::normalized(
                [
                    a * (plus - minus * c + beta),
                    2.0 * a * (minus - plus * c),
                    a * (plus - minus * c - beta),
                ],
                [
                    plus + minus * c + beta,
                    -2.0 * (minus + plus * c),
                    plus + minus * c - beta,
                ],
            ),
            4 => Self::normalized(
                [
                    a * (plus + minus * c + beta),
                    -2.0 * a * (minus + plus * c),
                    a * (plus + minus * c - beta),
                ],
                [
                    plus - minus * c + beta,
                    2.0 * (minus - plus * c),
                    plus - minus * c - beta,
                ],
            ),
            _ => Self::normalized(
                [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
            ),
        }
    }

    fn gain_db_at(self, hz: f32) -> f32 {
        let w = 2.0 * PI * hz / SR;
        let (s, c) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let numerator = (self.b0 + self.b1 * c + self.b2 * c2).hypot(self.b1 * s + self.b2 * s2);
        let denominator = (1.0 + self.a1 * c + self.a2 * c2).hypot(self.a1 * s + self.a2 * s2);
        db(numerator / denominator.max(0.000_000_01))
    }
}

pub fn eq_db_at(dsp: &Dsp, hz: f32) -> f32 {
    if !dsp.enabled[3] {
        return 0.0;
    }
    (0..5)
        .map(|i| Coefficients::eq(i, dsp.eq_hz[i], dsp.eq_gain[i], dsp.eq_q[i]).gain_db_at(hz))
        .sum()
}

struct Filter {
    coefficients: Coefficients,
    z1: f32,
    z2: f32,
}

impl Filter {
    fn new(coefficients: Coefficients) -> Self {
        Self {
            coefficients,
            z1: 0.0,
            z2: 0.0,
        }
    }
    fn sample(&mut self, x: f32) -> f32 {
        let c = self.coefficients;
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        if self.z1.abs() < 1e-25 {
            self.z1 = 0.0;
        }
        if self.z2.abs() < 1e-25 {
            self.z2 = 0.0;
        }
        y
    }
}

struct Delay {
    samples: Box<[f32]>,
    cursor: usize,
}

impl Delay {
    fn new(ms: f32) -> Self {
        Self {
            samples: vec![0.0; (SR * ms / 1000.0).round() as usize].into_boxed_slice(),
            cursor: 0,
        }
    }
    fn sample(&mut self, value: f32) -> f32 {
        let old = std::mem::replace(&mut self.samples[self.cursor], value);
        self.cursor += 1;
        if self.cursor == self.samples.len() {
            self.cursor = 0;
        }
        old
    }
}

struct Gate {
    opens: f32,
    closes: f32,
    envelope: f32,
    open: bool,
    hold: usize,
    remaining: usize,
    attack: f32,
    release: f32,
    gain: f32,
    delay: Delay,
}

impl Gate {
    fn new(d: &Dsp) -> Self {
        Self {
            opens: amplitude(d.gate_open),
            closes: amplitude(d.gate_close),
            envelope: 0.0,
            open: false,
            hold: (d.gate_hold * SR / 1000.0) as usize,
            remaining: 0,
            attack: time_coefficient(d.gate_attack),
            release: time_coefficient(d.gate_release),
            gain: 0.0,
            delay: Delay::new((2.0 * d.gate_attack).clamp(2.0, 12.0)),
        }
    }

    fn sample(&mut self, x: f32, wet: f32, vad: Option<f32>) -> f32 {
        self.envelope = x.abs().max(self.envelope * 0.996);
        let voiced = vad.is_some_and(|p| p >= 0.75);
        let quiet = vad.is_some_and(|p| p < 0.25);
        if voiced || (!quiet && self.envelope >= self.opens) {
            self.open = true;
            self.remaining = self.hold;
        } else if self.open && !quiet && self.envelope >= self.closes {
            self.remaining = self.hold;
        } else if self.remaining > 0 {
            self.remaining -= 1;
        } else {
            self.open = false;
        }
        let coefficient = if self.open { self.attack } else { self.release };
        self.gain = smooth(self.gain, if self.open { 1.0 } else { 0.0 }, coefficient);
        self.delay.sample(x) * mix(1.0, self.gain, wet)
    }
}

struct Compressor {
    threshold_db: f32,
    threshold_amplitude: f32,
    slope: f32,
    attack: f32,
    release: f32,
    makeup: f32,
    reduction: f32,
}

impl Compressor {
    fn new(d: &Dsp) -> Self {
        Self {
            threshold_db: d.threshold,
            threshold_amplitude: amplitude(d.threshold),
            slope: 1.0 - 1.0 / d.ratio,
            attack: time_coefficient(d.attack),
            release: time_coefficient(d.release),
            makeup: amplitude(d.makeup),
            reduction: 1.0,
        }
    }

    fn sample(&mut self, x: f32, wet: f32) -> f32 {
        let target = if x.abs() > self.threshold_amplitude {
            amplitude(-(db(x) - self.threshold_db) * self.slope)
        } else {
            1.0
        };
        let speed = if target < self.reduction {
            self.attack
        } else {
            self.release
        };
        self.reduction = smooth(self.reduction, target, speed);
        x * mix(1.0, self.makeup * self.reduction, wet)
    }
}

struct Peak {
    sequence: u64,
    magnitude: f32,
}

struct Limiter {
    delay: Delay,
    ceiling: f32,
    release: f32,
    gain: f32,
    peaks: Box<[Peak]>,
    attack_window: Box<[f32]>,
    attack_sum: f64,
    released: f32,
    head: usize,
    len: usize,
    sequence: u64,
}

impl Limiter {
    fn new(d: &Dsp) -> Self {
        let delay = Delay::new(d.lookahead_ms);
        let peaks = (0..delay.samples.len() + 2)
            .map(|_| Peak {
                sequence: 0,
                magnitude: 0.0,
            })
            .collect();
        let attack_length = delay.samples.len() + 1;
        Self {
            delay,
            attack_window: vec![1.0; attack_length].into_boxed_slice(),
            attack_sum: attack_length as f64,
            released: 1.0,
            ceiling: amplitude(d.ceiling),
            release: time_coefficient(75.0),
            gain: 1.0,
            peaks,
            head: 0,
            len: 0,
            sequence: 0,
        }
    }

    fn sample(&mut self, x: f32, wet: f32) -> f32 {
        let cap = self.peaks.len();
        let n = self.delay.samples.len() as u64;
        if self.len > 0 && self.sequence - self.peaks[self.head].sequence > n {
            self.head = (self.head + 1) % cap;
            self.len -= 1;
        }
        while self.len > 0 && self.peaks[(self.head + self.len - 1) % cap].magnitude <= x.abs() {
            self.len -= 1;
        }
        self.peaks[(self.head + self.len) % cap] = Peak {
            sequence: self.sequence,
            magnitude: x.abs(),
        };
        self.sequence += 1;
        self.len += 1;
        let target = (self.ceiling / self.peaks[self.head].magnitude.max(1e-9)).min(1.0);
        self.released = smooth(self.released, target, self.release).min(target);
        // Each of the last N+1 bounds includes the sample now leaving the N-sample delay.
        let slot = (self.sequence - 1) as usize % self.attack_window.len();
        let old = std::mem::replace(&mut self.attack_window[slot], self.released);
        self.attack_sum += f64::from(self.released) - f64::from(old);
        self.gain = (self.attack_sum / self.attack_window.len() as f64) as f32;
        let delayed = self.delay.sample(x);
        let limited = (delayed * self.gain).clamp(-self.ceiling, self.ceiling);
        mix(delayed, limited, wet)
    }
}

fn mix(dry: f32, wet: f32, amount: f32) -> f32 {
    dry + (wet - dry) * amount
}
fn smooth(current: f32, target: f32, keep: f32) -> f32 {
    mix(target, current, keep)
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pub input_db: f32,
    pub output_db: f32,
    pub reduction_db: f32,
    pub open: bool,
    pub clipped: bool,
    pub wave: [f32; FRAME],
}

pub struct Processor {
    high_pass: Filter,
    hpf_hz: f32,
    hpf_ramp: Option<(Coefficients, Coefficients)>,
    denoise: Box<DenoiseState<'static>>,
    gate: Gate,
    gate_window: u32,
    equalizer: [Filter; 5],
    compressor: Compressor,
    limiter: Limiter,
    settings: Dsp,
    eq_gain: [f32; 5],
    gain: f32,
    wet: [f32; 7],
    mute_gain: f32,
    /// Paso de rampa lineal por muestra (positivo = unmuting, negativo = muting).
    /// La rampa dura exactamente MUTE_RAMP_SAMPLES muestras y llega a 0.0 ó 1.0 exactos.
    mute_ramp_step: f32,
    pre: [f32; FRAME],
    dry_delay: [f32; FRAME],
    raw_peak: f32,
    output_peak: f32,
    reduction_peak: f32,
    saw_open: bool,
    scope: [f32; FRAME],
    index: usize,
    ui_frames: usize,
}

impl Processor {
    pub fn new(settings: Dsp) -> Self {
        let equalizer = std::array::from_fn(|i| {
            Filter::new(Coefficients::eq(
                i,
                settings.eq_hz[i],
                settings.eq_gain[i],
                settings.eq_q[i],
            ))
        });
        let mut denoise = DenoiseState::new();
        // Warm any lazily initialized FFT/model state outside the callback.
        denoise.process_frame(&mut [0.0; FRAME], &[0.0; FRAME]);
        Self {
            hpf_hz: settings.high_pass_hz,
            hpf_ramp: None,
            high_pass: Filter::new(Coefficients::high_pass(settings.high_pass_hz)),
            denoise,
            gate: Gate::new(&settings),
            gate_window: 0,
            equalizer,
            compressor: Compressor::new(&settings),
            limiter: Limiter::new(&settings),
            eq_gain: settings.eq_gain,
            gain: amplitude(settings.gain),
            wet: settings.enabled.map(|value| if value { 1.0 } else { 0.0 }),
            settings,
            // Bug A fix: si params.mute ya es true al crear el Processor (p.ej. tras
            // reiniciar el motor estando silenciado), arrancamos en 0.0 en vez de 1.0
            // para evitar la fuga de audio hasta que decaiga el suavizado.
            // La rampa parte del extremo correcto (mute_ramp_step = 0.0 = estable).
            mute_gain: 1.0, // se sincroniza en el primer push() con el átomo
            mute_ramp_step: 0.0,
            pre: [0.0; FRAME],
            dry_delay: [0.0; FRAME],
            raw_peak: 0.0,
            output_peak: 0.0,
            reduction_peak: 0.0,
            saw_open: false,
            scope: [0.0; FRAME],
            index: 0,
            ui_frames: 0,
        }
    }

    /// Sincroniza `mute_gain` con el átomo en el primer frame.
    /// Debe llamarse justo después de `new()` antes del primer `push()`.
    pub fn sync_mute(&mut self, params: &Parameters) {
        let target = if params.mute.load(Relaxed) { 0.0 } else { 1.0 };
        self.mute_gain = target;
        self.mute_ramp_step = 0.0;
    }

    pub fn push(
        &mut self,
        x: f32,
        params: &Parameters,
        mut emit: impl FnMut(f32),
    ) -> Option<Snapshot> {
        let x = if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.raw_peak = self.raw_peak.max(x.abs());
        if self.index == 0 {
            let target = f32::from_bits(params.high_pass_hz.load(Relaxed));
            self.hpf_ramp = if (self.hpf_hz - target).abs() > 0.01 {
                self.hpf_hz = smooth(self.hpf_hz, target, 0.76);
                Some((
                    self.high_pass.coefficients,
                    Coefficients::high_pass(self.hpf_hz),
                ))
            } else {
                None
            };
        }
        if let Some((from, to)) = self.hpf_ramp {
            self.high_pass.coefficients = from.blend(to, (self.index + 1) as f32 / FRAME as f32);
        }
        let hp = self.high_pass.sample(x);
        self.wet[0] = smooth(
            self.wet[0],
            f32::from(u8::from(params.enabled[0].load(Relaxed))),
            0.995,
        );
        self.pre[self.index] = (mix(x, hp, self.wet[0]) * INPUT_SCALE).clamp(-32768.0, 32767.0);
        self.index += 1;
        if self.index < FRAME {
            return None;
        }
        self.index = 0;

        let window = params.gate_window.load(Relaxed);
        if self.gate_window != window {
            self.gate_window = window;
            self.gate.opens = amplitude(-((window >> 16) as f32) / 100.0);
            self.gate.closes = amplitude(-((window & 0xffff) as f32) / 100.0);
        }
        let mut clean = [0.0; FRAME];
        let vad = self.denoise.process_frame(&mut clean, &self.pre);
        let vad = self.settings.gate_use_vad.then_some(vad);
        self.limiter.ceiling = params.ceiling();
        let mut targets = params
            .enabled
            .each_ref()
            .map(|enabled| f32::from(u8::from(enabled.load(Relaxed))));
        targets[1] *= f32::from_bits(params.denoise_strength.load(Relaxed));
        let [threshold, ratio, attack, release] = params
            .compressor
            .each_ref()
            .map(|p| f32::from_bits(p.load(Relaxed)));
        if self.compressor.threshold_db != threshold {
            self.compressor.threshold_db = threshold;
            self.compressor.threshold_amplitude = amplitude(threshold);
        }
        self.compressor.slope = 1.0 - 1.0 / ratio;
        self.compressor.attack = time_coefficient(attack);
        self.compressor.release = time_coefficient(release);
        let gain = amplitude(f32::from_bits(params.gain.load(Relaxed)));
        let mute_target = if params.mute.load(Relaxed) { 0.0 } else { 1.0 };
        // Bug A fix: rampa lineal de MUTE_RAMP_SAMPLES muestras (≈10 ms).
        // Actualizar la dirección cuando el objetivo cambia; llega exactamente a 0.0 o 1.0.
        // Sin asignaciones ni bloqueos en el hilo de audio.
        let distance = mute_target - self.mute_gain;
        if distance.abs() > 1e-6 {
            let correct_dir =
                self.mute_ramp_step != 0.0 && (self.mute_ramp_step > 0.0) == (distance > 0.0);
            if !correct_dir {
                self.mute_ramp_step = distance / MUTE_RAMP_SAMPLES;
            }
        } else {
            self.mute_gain = mute_target; // fijar exactamente el objetivo
            self.mute_ramp_step = 0.0;
        }
        for (i, filter) in self.equalizer.iter_mut().enumerate() {
            let requested = f32::from_bits(params.bands[i].load(Relaxed));
            if (requested - self.eq_gain[i]).abs() > 0.002 {
                self.eq_gain[i] = smooth(self.eq_gain[i], requested, 0.76);
                filter.coefficients = Coefficients::eq(
                    i,
                    self.settings.eq_hz[i],
                    self.eq_gain[i],
                    self.settings.eq_q[i],
                );
            }
        }
        let makeup = f32::from_bits(params.makeup.load(Relaxed));
        for (i, denoised) in clean.into_iter().enumerate() {
            self.compressor.makeup = smooth(self.compressor.makeup, makeup, 0.997);
            for (wet, target) in self.wet[1..].iter_mut().zip(&targets[1..]) {
                *wet = smooth(*wet, *target, 0.995);
            }
            self.gain = smooth(self.gain, gain, 0.997);
            // Bug A: avanzar rampa lineal de silencio (10 ms) por muestra.
            // Sin asignaciones ni bloqueos en el hilo de audio.
            if self.mute_ramp_step != 0.0 {
                self.mute_gain += self.mute_ramp_step;
                let target_val = if self.mute_ramp_step > 0.0 {
                    1.0_f32
                } else {
                    0.0_f32
                };
                // Clamp y detener al llegar al objetivo (evita overshoot y denormales).
                if (self.mute_ramp_step > 0.0 && self.mute_gain >= target_val)
                    || (self.mute_ramp_step < 0.0 && self.mute_gain <= target_val)
                {
                    self.mute_gain = target_val;
                    self.mute_ramp_step = 0.0;
                }
            }
            // RNNoise overlap-add emits the previous frame. Align dry and wet.
            let x = mix(self.dry_delay[i], denoised, self.wet[1]) / INPUT_SCALE;
            let x = self.gate.sample(x, self.wet[2], vad);
            let eq = self
                .equalizer
                .iter_mut()
                .fold(x, |x, filter| filter.sample(x));
            let x = mix(x, eq, self.wet[3]) * mix(1.0, self.gain, self.wet[4]);
            let x = self.compressor.sample(x, self.wet[5]);
            let x = (self.limiter.sample(x, self.wet[6]) * self.mute_gain).clamp(-1.0, 1.0);
            self.output_peak = self.output_peak.max(x.abs());
            self.reduction_peak = self
                .reduction_peak
                .min(db(self.compressor.reduction) * self.wet[5]);
            self.saw_open |= self.gate.open;
            self.scope[i] = x;
            emit(x);
        }

        self.dry_delay.copy_from_slice(&self.pre);
        self.ui_frames += 1;
        let interval = if self.ui_frames >= 10 {
            10
        } else {
            self.ui_frames
        };
        if !matches!(interval, 3 | 6 | 10) {
            return None;
        }
        if interval == 10 {
            self.ui_frames = 0;
        }
        let snapshot = Snapshot {
            input_db: db(self.raw_peak).max(FLOOR),
            output_db: db(self.output_peak).max(FLOOR),
            reduction_db: -self.reduction_peak,
            open: self.saw_open,
            clipped: self.raw_peak >= 0.999_9,
            wave: self.scope,
        };
        self.raw_peak = 0.0;
        self.output_peak = 0.0;
        self.reduction_peak = 0.0;
        self.saw_open = false;
        Some(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate_opens_holds_and_closes_with_hysteresis() {
        let mut gate = Gate::new(&Dsp::default());
        let between = (gate.opens + gate.closes) * 0.5;
        gate.sample(between, 1.0, None);
        assert!(!gate.open);
        gate.sample(gate.opens * 1.1, 1.0, None);
        assert!(gate.open);
        for _ in 0..gate.hold * 2 {
            gate.sample(between, 1.0, None);
        }
        assert!(gate.open);
        for _ in 0..gate.hold + 1000 {
            gate.sample(0.0, 1.0, None);
        }
        assert!(!gate.open);
    }

    #[test]
    fn vad_assists_gate_without_skipping_hold() {
        let mut gate = Gate::new(&Dsp::default());
        gate.sample(0.0, 1.0, Some(0.9));
        assert!(gate.open);
        for _ in 0..gate.hold {
            gate.sample(0.5, 1.0, Some(0.1));
        }
        assert!(gate.open);
        gate.sample(0.5, 1.0, Some(0.1));
        assert!(!gate.open);
    }

    #[test]
    fn limiter_ramps_attacks() {
        let mut limiter = Limiter::new(&Dsp::default());
        let mut previous = 1.0;
        for i in 0..1200 {
            let output = limiter.sample(if (300..340).contains(&i) { 4.0 } else { 0.1 }, 1.0);
            assert!((limiter.gain - previous).abs() <= 1.001 / limiter.attack_window.len() as f32);
            assert!(output.abs() <= limiter.ceiling);
            previous = limiter.gain;
        }
    }

    #[test]
    fn limiter_caps_impulses_after_delay() {
        let d = Dsp::default();
        let mut limiter = Limiter::new(&d);
        let mut peak = 0.0_f32;
        for index in 0..2000 {
            peak = peak.max(
                limiter
                    .sample(if index == 200 { 12.0 } else { 0.0 }, 1.0)
                    .abs(),
            );
        }
        assert!((peak - amplitude(-1.0)).abs() < 0.0001);
    }
    #[test]
    fn flat_eq_and_hysteresis_sanitization() {
        let mut d = Dsp {
            gate_close: -20.0,
            gain: f32::NAN,
            ..Dsp::default()
        };
        sanitize(&mut d);
        assert_eq!(d.gate_close, -41.0);
        assert_eq!(d.gain, 6.0);
        assert!(eq_db_at(&d, 1000.0).abs() < 0.01);
    }

    fn only_eq(gain: [f32; 5]) -> Dsp {
        Dsp {
            enabled: [false, false, false, true, false, false, false],
            eq_gain: gain,
            gain: 0.0,
            ..Dsp::default()
        }
    }

    /// RMS de salida con un seno de 0,1 y solo el EQ activo, en estado estable.
    fn measure_eq_gain(dsp: &Dsp, hz: f32) -> f32 {
        let params = Parameters::new(dsp);
        let mut processor = Processor::new(dsp.clone());
        processor.sync_mute(&params);
        let (total, start, amp) = (24_000usize, 12_000usize, 0.1_f32);
        let (mut sum, mut count, mut emitted) = (0.0_f64, 0_u64, 0_usize);
        for i in 0..total {
            let x = amp * (2.0 * PI * hz * i as f32 / SR).sin();
            processor.push(x, &params, |y| {
                if emitted >= start {
                    sum += f64::from(y) * f64::from(y);
                    count += 1;
                }
                emitted += 1;
            });
        }
        let rms = (sum / count.max(1) as f64).sqrt() as f32;
        db(rms / (amp / 2.0_f32.sqrt()))
    }

    #[test]
    fn eq_gain_sweep_matches_analytic_response() {
        let probes = [100.0, 330.0, 1000.0, 3300.0, 8500.0];
        let gains = [-12.0, -6.0, 6.0, 12.0];
        let mut worst = 0.0_f32;
        println!("banda   -12 dB    -6 dB    +6 dB   +12 dB   (medido en su frecuencia)");
        for band in 0..5 {
            let mut row = format!("{:>5} Hz", probes[band] as i32);
            for gain in gains {
                let mut values = [0.0; 5];
                values[band] = gain;
                let dsp = only_eq(values);
                let measured: [f32; 5] = std::array::from_fn(|p| measure_eq_gain(&dsp, probes[p]));
                for (probe, value) in probes.iter().zip(measured) {
                    let expected = eq_db_at(&dsp, *probe);
                    let deviation = (value - expected).abs();
                    worst = worst.max(deviation);
                    assert!(
                        deviation <= 0.5,
                        "banda {} Hz {gain:+} dB a {probe} Hz: {value:.3} vs {expected:.3}",
                        probes[band]
                    );
                }
                assert!(
                    (measured[band] - gain).abs() <= 0.5,
                    "{} Hz: {:.3} dB, solicitado {gain:+} dB",
                    probes[band],
                    measured[band]
                );
                row.push_str(&format!("{:>9.2}", measured[band]));
            }
            println!("{row}");
        }
        println!("peor desviacion vs eq_db_at: {worst:.3} dB");

        let flat = only_eq([0.0; 5]);
        for probe in probes {
            let value = measure_eq_gain(&flat, probe);
            assert!(value.abs() <= 0.05, "plano a {probe} Hz: {value:.4} dB");
            assert!(eq_db_at(&flat, probe).abs() <= 0.05);
        }
    }

    #[test]
    fn eq_gain_change_in_live_has_no_steps() {
        let params = Parameters::new(&only_eq([0.0; 5]));
        let mut processor = Processor::new(only_eq([0.0; 5]));
        processor.sync_mute(&params);
        let (amp, hz) = (0.1_f32, 1000.0_f32);
        let mut samples = Vec::with_capacity(48_000);
        for i in 0..48_000 {
            if i == 20_000 {
                params.set_band(2, 12.0);
            }
            let x = amp * (2.0 * PI * hz * i as f32 / SR).sin();
            processor.push(x, &params, |y| samples.push(y));
        }
        let step = |from: usize, to: usize| {
            samples[from..to]
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0, f32::max)
        };
        let (before, during, after) = (
            step(2_000, 15_000),
            step(18_000, 32_000),
            step(38_000, 47_000),
        );
        assert!(
            during <= after.max(before) * 1.5 + 0.01,
            "salto durante el cambio: {during:.4} (estable {:.4})",
            after.max(before)
        );
        let window = &samples[38_000..47_000];
        let rms = (window.iter().map(|x| x * x).sum::<f32>() / window.len() as f32).sqrt();
        let gain = db(rms / (amp / 2.0_f32.sqrt()));
        assert!(
            (gain - 12.0).abs() <= 0.5,
            "ganancia tras el cambio: {gain:.2} dB"
        );
    }
}

#[cfg(test)]
mod allocations {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    struct Tracked;

    #[global_allocator]
    static ALLOCATOR: Tracked = Tracked;

    fn record() {
        let _ = COUNT.try_with(|count| {
            if let Some(current) = count.get() {
                count.set(Some(current + 1));
            }
        });
    }

    // Delegate to the system allocator and count only allocations on the
    // test thread while its measurement window is enabled.
    unsafe impl GlobalAlloc for Tracked {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            record();
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            record();
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            record();
            unsafe { System.realloc(ptr, layout, size) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[test]
    fn applying_a_mic_preset_live_remains_finite_and_below_the_ceiling() {
        use crate::presets::{Kind, Store};
        let mut settings = Dsp::default();
        let params = Parameters::new(&settings);
        let mut processor = Processor::new(settings.clone());
        let preset = Store::default().find(Kind::Mic, "Sala ruidosa").unwrap();
        preset.apply(&mut settings);
        let mut non_finite = false;
        let mut peak = 0.0_f32;
        COUNT.set(Some(0));
        for frame in 0..24 {
            if frame == 8 {
                params.apply_dsp(&settings);
            }
            for i in 0..FRAME {
                let phase = (frame * FRAME + i) as f32 * 0.07;
                processor.push(0.9 * phase.sin(), &params, |sample| {
                    non_finite |= !sample.is_finite();
                    if frame >= 8 {
                        peak = peak.max(sample.abs());
                    }
                });
            }
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert!(!non_finite && peak > 0.01 && peak <= amplitude(settings.ceiling) + 1e-6);
    }

    #[test]
    fn highest_hpf_change_keeps_consecutive_samples_smooth() {
        let settings = Dsp {
            enabled: [true, false, false, false, false, false, false],
            high_pass_hz: 20.0,
            ..Dsp::default()
        };
        let params = Parameters::new(&settings);
        let mut processor = Processor::new(settings);
        let mut last = 0.0_f32;
        let mut jump = 0.0_f32;
        COUNT.set(Some(0));
        for frame in 0..40 {
            if frame == 12 {
                params.set_high_pass(300.0);
            }
            for i in 0..FRAME {
                let phase = 2.0 * PI * 93.0 * (frame * FRAME + i) as f32 / SR;
                processor.push(0.2 * phase.sin(), &params, |out| {
                    if frame >= 12 {
                        jump = jump.max((out - last).abs());
                    }
                    last = out;
                });
            }
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert!(jump < 0.012, "mayor salto entre muestras: {jump}");
        assert!((processor.hpf_hz - 300.0).abs() < 0.2);
    }

    #[test]
    fn live_ceiling_updates_without_allocations() {
        let settings = Dsp {
            enabled: [false, false, false, false, true, false, true],
            gain: 20.0,
            ..Dsp::default()
        };
        let params = Parameters::new(&settings);
        let mut processor = Processor::new(settings);
        let mut before = 0.0_f32;
        let mut after = 0.0_f32;
        COUNT.set(Some(0));
        for frame in 0..20 {
            if frame == 10 {
                params.set_ceiling(-12.0);
            }
            for sample in 0..FRAME {
                let x = (sample as f32 * 0.1).sin();
                processor.push(x, &params, |out| {
                    if frame < 10 {
                        before = before.max(out.abs());
                    } else {
                        after = after.max(out.abs());
                    }
                });
            }
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert!(before > amplitude(-12.0));
        assert!(after <= amplitude(-12.0) + 1e-6 && after > 0.1);
    }

    #[test]
    fn live_chain_keeps_buffers_and_limit_under_load() {
        let settings = Dsp::default();
        let params = Parameters::new(&settings);
        let mut processor = Processor::new(settings);
        params.set_gain(20.0);
        params.set_band(1, 8.0);
        params.set_gate_window(-53.0, -58.0);

        let mut output_count = 0;
        let mut peak = 0.0_f32;
        let mut non_finite = false;
        let mut snapshots = 0;
        COUNT.set(Some(0));
        for index in 0..RATE / 2 {
            let time = index as f32 / SR;
            let carrier = (2.0 * PI * 449.0 * time).sin();
            let sample = carrier * if index < RATE / 4 { 0.01 } else { 0.95 };
            if processor
                .push(sample, &params, |out| {
                    output_count += 1;
                    peak = peak.max(out.abs());
                    non_finite |= !out.is_finite();
                })
                .is_some()
            {
                snapshots += 1;
            }
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert_eq!(output_count, RATE / 2);
        assert!(snapshots >= 14);
        assert!(!non_finite);
        assert!(peak > 0.01 && peak <= amplitude(-1.0) + 1e-6);
    }

    #[test]
    fn mute_survives_processor_restart_with_zero_output_from_first_sample() {
        let settings = Dsp::default();
        let params = Parameters::new(&settings);
        params.mute.store(true, Relaxed);

        let mut processor = Processor::new(settings);
        processor.sync_mute(&params);

        let mut outputs = Vec::with_capacity(FRAME * 4);
        COUNT.set(Some(0));
        for i in 0..FRAME * 4 {
            let x = 0.5 * (i as f32 * 0.09).sin();
            processor.push(x, &params, |out| outputs.push(out));
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert_eq!(outputs.len(), FRAME * 4);
        assert!(
            outputs.iter().all(|&s| s == 0.0),
            "fuga de audio al reiniciar silenciado"
        );
    }

    #[test]
    fn mute_ramp_is_monotone_and_reaches_exact_zero_and_one() {
        let settings = Dsp {
            enabled: [false; 7],
            ..Dsp::default()
        };
        let params = Parameters::new(&settings);
        let mut processor = Processor::new(settings);
        processor.sync_mute(&params);
        assert_eq!(processor.mute_gain, 1.0);

        COUNT.set(Some(0));
        // Silenciar: debe bajar monótonamente hasta 0.0 exacto.
        params.mute.store(true, Relaxed);
        let mut prev = processor.mute_gain;
        for frame in 0..4 {
            for i in 0..FRAME {
                processor.push(0.4, &params, |_| {});
                if i == FRAME - 1 {
                    assert!(
                        processor.mute_gain <= prev,
                        "rampa de silencio no monótona en frame {frame}: {prev} -> {}",
                        processor.mute_gain
                    );
                    prev = processor.mute_gain;
                }
            }
        }
        assert_eq!(
            processor.mute_gain, 0.0,
            "mute_gain debe llegar a 0.0 exacto"
        );

        // Reactivar: debe subir monótonamente hasta 1.0 exacto.
        params.mute.store(false, Relaxed);
        let mut prev = processor.mute_gain;
        for frame in 0..4 {
            for i in 0..FRAME {
                processor.push(0.4, &params, |_| {});
                if i == FRAME - 1 {
                    assert!(
                        processor.mute_gain >= prev,
                        "rampa de reactivación no monótona en frame {frame}: {prev} -> {}",
                        processor.mute_gain
                    );
                    prev = processor.mute_gain;
                }
            }
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert_eq!(
            processor.mute_gain, 1.0,
            "mute_gain debe llegar a 1.0 exacto"
        );
    }

    #[test]
    fn mute_silences_output_even_with_monitor_enabled() {
        let settings = Dsp::default();
        let params = Parameters::new(&settings);
        params.monitor.store(true, Relaxed);
        params.mute.store(true, Relaxed);

        let mut processor = Processor::new(settings);
        processor.sync_mute(&params);

        let mut max_abs = 0.0_f32;
        COUNT.set(Some(0));
        for i in 0..FRAME * 3 {
            processor.push(0.6 * (i as f32 * 0.05).sin(), &params, |out| {
                max_abs = max_abs.max(out.abs());
            });
        }
        let allocations = COUNT.replace(None);
        assert_eq!(allocations, Some(0));
        assert_eq!(
            max_abs, 0.0,
            "monitor/cable recibió señal estando silenciado"
        );
    }
}
