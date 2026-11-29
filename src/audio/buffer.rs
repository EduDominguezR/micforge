use std::time::Duration;

pub(super) struct AdaptiveBuffer {
    target_ms: u32,
    observed: u64,
    recent: [Option<Duration>; 2],
}

impl AdaptiveBuffer {
    pub(super) fn new(target_ms: u32) -> Self {
        Self {
            target_ms,
            observed: 0,
            recent: [None; 2],
        }
    }

    pub(super) fn observe(&mut self, now: Duration, underruns: u64) -> Option<u32> {
        let count = underruns.saturating_sub(self.observed).min(3);
        self.observed = underruns;
        if self.target_ms >= 40 {
            return None;
        }
        for _ in 0..count {
            if self.recent[0]
                .is_some_and(|first| now.saturating_sub(first) <= Duration::from_secs(10))
            {
                self.target_ms = (self.target_ms + 5).min(40);
                self.recent = [None; 2];
                return Some(self.target_ms);
            }
            self.recent = [self.recent[1], Some(now)];
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raises_after_three_recent_underruns_only() {
        let mut buffer = AdaptiveBuffer::new(15);
        assert_eq!(buffer.observe(Duration::from_secs(0), 1), None);
        assert_eq!(buffer.observe(Duration::from_secs(12), 2), None);
        assert_eq!(buffer.observe(Duration::from_secs(13), 3), None);
        assert_eq!(buffer.observe(Duration::from_secs(14), 4), Some(20));
        assert_eq!(buffer.observe(Duration::from_secs(90), 4), None);
    }

    #[test]
    fn caps_growth_without_lowering_a_configured_target() {
        let mut buffer = AdaptiveBuffer::new(38);
        assert_eq!(buffer.observe(Duration::ZERO, 3), Some(40));
        assert_eq!(buffer.observe(Duration::from_secs(1), 6), None);
        let mut manual = AdaptiveBuffer::new(55);
        assert_eq!(manual.observe(Duration::ZERO, 9), None);
        assert_eq!(manual.target_ms, 55);
    }
}
