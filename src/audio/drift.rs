pub(super) struct PlaybackClock {
    input_per_output: f64,
    target: usize,
}

impl PlaybackClock {
    pub(super) fn new(input_rate: u32, output_rate: u32, target: usize) -> Self {
        Self {
            input_per_output: f64::from(input_rate) / f64::from(output_rate),
            target,
        }
    }

    #[cfg(windows)]
    pub(super) fn set_target(&mut self, target: usize) {
        self.target = target;
    }

    pub(super) fn step(&self, occupancy: usize) -> f64 {
        let adjustment = ((occupancy as f64 - self.target as f64) * 0.000_003).clamp(-0.006, 0.006);
        self.input_per_output * (1.0 + adjustment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occupancy_stays_bounded_with_clock_drift() {
        let target = 720;
        for drift in [-0.001, 0.001] {
            let controller = PlaybackClock::new(48_000, 48_000, target);
            let mut queue = target as f64;
            for _ in 0..24000 {
                let step = controller.step(queue.round() as usize);
                queue += 128.0 * (1.0 + drift - step);
                assert!((300.0..=1150.0).contains(&queue));
            }
            assert!((queue - target as f64 - drift / 0.000_003).abs() < 3.0);
        }
    }
}
