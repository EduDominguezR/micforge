use std::f32::consts::PI;

const MAX_TAPS: usize = 48;
const PHASES: usize = 64;

pub(super) struct Sinc {
    weights: Box<[[f32; MAX_TAPS]]>,
    history: [f32; 2 * MAX_TAPS],
    taps: usize,
    cursor: usize,
}

impl Sinc {
    pub(super) fn new(from: u32, to: u32) -> Self {
        let taps = if from >= 88_200 { 48 } else { 24 };
        let cutoff = (to as f32 / from as f32).min(1.0) * 0.88;
        let weights = (0..=PHASES)
            .map(|phase| {
                let mut coefficients = [0.0; MAX_TAPS];
                for (i, coefficient) in coefficients[..taps].iter_mut().enumerate() {
                    let fraction = phase as f32 / PHASES as f32;
                    let x = PI * (i as f32 - (taps as f32 / 2.0 - 1.0) - fraction) * cutoff;
                    let sinc = if x.abs() < 1e-6 { 1.0 } else { x.sin() / x };
                    let window = 0.5 - 0.5 * (2.0 * PI * i as f32 / (taps - 1) as f32).cos();
                    *coefficient = sinc * window;
                }
                let sum: f32 = coefficients.iter().sum();
                for coefficient in &mut coefficients[..taps] {
                    *coefficient /= sum;
                }
                coefficients
            })
            .collect();
        Self {
            weights,
            taps,
            history: [0.0; 2 * MAX_TAPS],
            cursor: 0,
        }
    }

    pub(super) fn put(&mut self, sample: f32) {
        self.cursor = if self.cursor == 0 {
            self.taps - 1
        } else {
            self.cursor - 1
        };
        self.history[self.cursor] = sample;
        self.history[self.cursor + self.taps] = sample;
    }

    pub(super) fn get(&self, fraction: f64) -> f32 {
        let phase = fraction.clamp(0.0, 1.0) as f32 * PHASES as f32;
        let low = (phase as usize).min(PHASES - 1);
        let blend = phase - low as f32;
        let a = &self.weights[low];
        let b = &self.weights[low + 1];
        self.history[self.cursor..self.cursor + self.taps]
            .iter()
            .zip(a.iter().zip(b))
            .map(|(sample, (a, b))| sample * (a + (b - a) * blend))
            .sum()
    }

    pub(super) fn reset(&mut self) {
        self.history.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_distortion_and_noise() {
        let output_rate = 48_000;
        for rate in [44_100, 96_000] {
            for frequency in [1000.0, 8000.0] {
                let mut filter = Sinc::new(rate, output_rate);
                filter.reset();
                let mut credit = 0;
                let mut output = Vec::new();
                for i in 0..rate * 2 {
                    filter.put(
                        (std::f64::consts::TAU * frequency * f64::from(i) / f64::from(rate)).sin()
                            as f32,
                    );
                    credit += output_rate;
                    while credit >= rate {
                        credit -= rate;
                        output.push(f64::from(
                            filter.get(f64::from(credit) / f64::from(output_rate)),
                        ));
                    }
                }
                let output = &output[output_rate as usize..];
                let phase =
                    |i| std::f64::consts::TAU * frequency * i as f64 / f64::from(output_rate);
                let (s, c, power) =
                    output
                        .iter()
                        .enumerate()
                        .fold((0.0, 0.0, 0.0), |(s, c, power), (i, y)| {
                            (
                                s + y * phase(i).sin(),
                                c + y * phase(i).cos(),
                                power + y * y,
                            )
                        });
                let fundamental = 2.0 * (s * s + c * c) / output.len() as f64;
                let thdn = 10.0 * ((power - fundamental).max(1e-18) / fundamental).log10();
                println!("{rate} Hz → 48000 Hz, {frequency} Hz: {thdn:.1} dB THD+N");
                assert!(thdn < -60.0, "{rate}, {frequency}: {thdn:.1} dB");
            }
        }
    }
}
