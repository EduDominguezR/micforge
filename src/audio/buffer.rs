use std::time::Duration;

pub(crate) enum Change {
    Raised(u32),
    Lowered(u32),
}

pub(super) struct AdaptiveBuffer {
    target_ms: u32,
    floor_ms: u32,
    observed: u64,
    recent: [Option<Duration>; 2],
    last_event: Duration,
}

impl AdaptiveBuffer {
    pub(super) fn new(target_ms: u32) -> Self {
        Self {
            target_ms,
            floor_ms: if target_ms > 40 { target_ms } else { 35 },
            observed: 0,
            recent: [None; 2],
            last_event: Duration::ZERO,
        }
    }

    pub(super) fn target_ms(&self) -> u32 {
        self.target_ms
    }

    /// Solo los descartes de cable (cortes audibles) suben el colchón o
    /// aplazan la bajada; las lecturas vacías de captura no lo tocan.
    pub(super) fn observe(&mut self, now: Duration, underruns: u64) -> Option<Change> {
        let count = underruns.saturating_sub(self.observed).min(3);
        self.observed = underruns;
        if count > 0 {
            self.last_event = now;
        }
        if self.target_ms < 40 {
            for _ in 0..count {
                if self.recent[0]
                    .is_some_and(|first| now.saturating_sub(first) <= Duration::from_secs(10))
                {
                    self.target_ms = (self.target_ms + 5).min(40);
                    self.recent = [None; 2];
                    self.last_event = now;
                    return Some(Change::Raised(self.target_ms));
                }
                self.recent = [self.recent[1], Some(now)];
            }
        }
        if self.target_ms > self.floor_ms
            && now.saturating_sub(self.last_event) >= Duration::from_secs(30 * 60)
        {
            self.target_ms -= 5;
            self.last_event = now;
            return Some(Change::Lowered(self.target_ms));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes(min: u64) -> Duration {
        Duration::from_secs(min * 60)
    }

    #[test]
    fn raises_after_three_recent_underruns_only() {
        let mut buffer = AdaptiveBuffer::new(15);
        assert!(buffer.observe(Duration::from_secs(0), 1).is_none());
        assert!(buffer.observe(Duration::from_secs(12), 2).is_none());
        assert!(buffer.observe(Duration::from_secs(13), 3).is_none());
        assert!(matches!(
            buffer.observe(Duration::from_secs(14), 4),
            Some(Change::Raised(20))
        ));
        assert!(buffer.observe(Duration::from_secs(90), 4).is_none());
    }

    #[test]
    fn capture_pauses_do_not_raise_or_postpone() {
        let mut buffer = AdaptiveBuffer::new(35);
        for second in 0..30 {
            assert!(buffer.observe(Duration::from_secs(second), 0).is_none());
        }
        assert_eq!(buffer.target_ms(), 35);
    }

    #[test]
    fn thirty_five_stays_put_without_cable_drops() {
        let mut buffer = AdaptiveBuffer::new(35);
        assert!(buffer.observe(minutes(1), 0).is_none());
        assert!(buffer.observe(minutes(61), 0).is_none());
        assert_eq!(buffer.target_ms(), 35);
    }

    #[test]
    fn lowers_after_thirty_clean_minutes_but_not_below_its_floor() {
        let mut buffer = AdaptiveBuffer::new(35);
        assert!(matches!(
            buffer.observe(minutes(1), 3),
            Some(Change::Raised(40))
        ));
        assert!(buffer.observe(minutes(30), 3).is_none());
        assert!(matches!(
            buffer.observe(minutes(31), 3),
            Some(Change::Lowered(35))
        ));
        assert!(buffer.observe(minutes(90), 3).is_none());
    }

    #[test]
    fn respects_a_manual_target_above_forty() {
        let mut buffer = AdaptiveBuffer::new(55);
        assert!(buffer.observe(Duration::ZERO, 9).is_none());
        assert!(buffer.observe(minutes(60), 9).is_none());
        assert_eq!(buffer.target_ms(), 55);
    }

    #[test]
    fn a_persisted_raise_can_come_back_down_after_a_clean_half_hour() {
        let mut buffer = AdaptiveBuffer::new(40);
        assert!(matches!(
            buffer.observe(minutes(30), 0),
            Some(Change::Lowered(35))
        ));
    }

    #[test]
    fn does_not_oscillate_around_the_floor() {
        let mut buffer = AdaptiveBuffer::new(35);
        assert!(matches!(
            buffer.observe(minutes(1), 3),
            Some(Change::Raised(40))
        ));
        assert!(matches!(
            buffer.observe(minutes(31), 3),
            Some(Change::Lowered(35))
        ));
        assert!(buffer
            .observe(minutes(31) + Duration::from_secs(1), 3)
            .is_none());
        assert!(matches!(
            buffer.observe(minutes(32), 6),
            Some(Change::Raised(40))
        ));
        assert!(buffer.observe(minutes(50), 6).is_none());
        assert!(matches!(
            buffer.observe(minutes(62), 6),
            Some(Change::Lowered(35))
        ));
    }
}
