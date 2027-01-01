//! Waiting longer and longer for what does not work or does not change, as each look takes power.

use std::time::Duration;

/// How long to wait before something is tried again. Twice as long each time, up to a limit.
pub struct Backoff {
    first: Duration,
    most: Duration,
    failed: u32,
}

impl Backoff {
    pub const fn new(first: Duration, most: Duration) -> Self {
        Self { first, most, failed: 0 }
    }

    /// It did not work once more.
    pub fn again(&mut self) -> Duration {
        let wait = self.first.saturating_mul(1 << self.failed.min(20)).min(self.most);
        self.failed += 1;
        wait
    }

    /// It worked, or there is a reason to think that it will now.
    pub fn reset(&mut self) {
        self.failed = 0;
    }
}

/// How long to leave the battery and the network alone once nothing has happened for so long.
#[cfg(any(target_os = "linux", test))]
pub fn lull(quiet: Duration) -> Duration {
    (quiet / 2).clamp(Duration::from_secs(1), Duration::from_secs(30))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_to_a_limit_and_start_over() {
        let mut backoff = Backoff::new(Duration::from_secs(2), Duration::from_secs(300));
        let waits: Vec<_> = (0..10).map(|_| backoff.again().as_secs()).collect();
        assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
        for _ in 0..100 {
            assert_eq!(backoff.again().as_secs(), 300);
        }
        backoff.reset();
        assert_eq!(backoff.again().as_secs(), 2);
    }

    #[test]
    fn a_quiet_page_is_hardly_looked_at() {
        let (mut at, mut looks) = (Duration::ZERO, Vec::new());
        while at < Duration::from_secs(300) {
            at += lull(at);
            looks.push(at.as_secs());
        }
        assert_eq!(looks[..3], [1, 2, 3], "soon after a touch nothing is missed");
        assert!(looks.len() < 22, "{looks:?}");
    }
}
