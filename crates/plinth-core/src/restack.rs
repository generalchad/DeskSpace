//! A circuit breaker for re-stacking windows: when something keeps undoing
//! the z-order Plinth sets, re-stacking again only makes the windows
//! flicker, so the breaker pauses it for a while.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far back re-stacks are counted. A normal Show Desktop or focus change
/// restacks a handful of times; a fight with another app restacks many times
/// a second.
pub const RESTACK_WINDOW: Duration = Duration::from_secs(5);

/// Re-stacks within `RESTACK_WINDOW` that trip the breaker. Thirty per five
/// seconds is about six a second sustained, which no person reaches by
/// pressing Win+D.
pub const RESTACK_LIMIT: usize = 30;

/// How long re-stacking pauses after the breaker trips.
pub const RESTACK_PAUSE: Duration = Duration::from_secs(30);

#[derive(Debug, Default)]
pub struct RestackLimiter {
    recent: VecDeque<Instant>,
    paused_until: Option<Instant>,
}

impl RestackLimiter {
    /// Whether re-stacking is paused at `now`.
    pub fn is_paused(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|until| now < until)
    }

    /// Records one re-stack at `now`. Returns true when this one trips the
    /// breaker: more than `RESTACK_LIMIT` re-stacks within `RESTACK_WINDOW`.
    /// Tripping starts a pause of `RESTACK_PAUSE` and clears the history.
    /// While paused, records are ignored and return false.
    pub fn record(&mut self, now: Instant) -> bool {
        if self.is_paused(now) {
            return false;
        }
        while let Some(&oldest) = self.recent.front() {
            if now.saturating_duration_since(oldest) >= RESTACK_WINDOW {
                self.recent.pop_front();
            } else {
                break;
            }
        }
        self.recent.push_back(now);
        if self.recent.len() > RESTACK_LIMIT {
            self.recent.clear();
            self.paused_until = Some(now + RESTACK_PAUSE);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_records_do_not_trip_and_the_thirty_first_does() {
        let t0 = Instant::now();
        let mut limiter = RestackLimiter::default();
        for index in 0..RESTACK_LIMIT {
            assert!(
                !limiter.record(t0 + Duration::from_millis(index as u64)),
                "record {index}"
            );
        }
        assert!(limiter.record(t0 + Duration::from_millis(RESTACK_LIMIT as u64)));
    }

    #[test]
    fn records_spread_out_age_out_and_never_trip() {
        let t0 = Instant::now();
        let mut limiter = RestackLimiter::default();
        let step = Duration::from_millis(200);
        for index in 0..100u64 {
            assert!(!limiter.record(t0 + step * index as u32), "record {index}");
        }
    }

    #[test]
    fn tripping_pauses_until_the_pause_has_passed() {
        let t0 = Instant::now();
        let mut limiter = RestackLimiter::default();
        for _ in 0..RESTACK_LIMIT {
            assert!(!limiter.record(t0));
        }
        assert!(limiter.record(t0));
        assert!(limiter.is_paused(t0));
        assert!(limiter.is_paused(t0 + RESTACK_PAUSE - Duration::from_millis(1)));
        assert!(!limiter.is_paused(t0 + RESTACK_PAUSE));
    }

    #[test]
    fn records_while_paused_are_ignored_and_do_not_extend_the_pause() {
        let t0 = Instant::now();
        let mut limiter = RestackLimiter::default();
        for _ in 0..RESTACK_LIMIT {
            assert!(!limiter.record(t0));
        }
        assert!(limiter.record(t0));
        let mid_pause = t0 + RESTACK_PAUSE / 2;
        assert!(!limiter.record(mid_pause));
        assert!(limiter.is_paused(mid_pause));
        assert!(!limiter.is_paused(t0 + RESTACK_PAUSE));
    }

    #[test]
    fn counting_starts_fresh_after_the_pause() {
        let t0 = Instant::now();
        let mut limiter = RestackLimiter::default();
        for _ in 0..RESTACK_LIMIT {
            assert!(!limiter.record(t0));
        }
        assert!(limiter.record(t0));
        assert!(limiter.recent.is_empty());
        let after = t0 + RESTACK_PAUSE;
        assert!(!limiter.is_paused(after));
        for index in 0..RESTACK_LIMIT {
            assert!(
                !limiter.record(after + Duration::from_millis(index as u64)),
                "record {index}"
            );
        }
        assert!(limiter.record(after + Duration::from_millis(RESTACK_LIMIT as u64)));
    }
}
