use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last: Instant,
}

impl TokenBucket {
    pub fn new_per_min(per_min: u32) -> Self {
        let per_min = per_min.max(1) as f64;
        Self {
            capacity: per_min,
            tokens: per_min,
            refill_per_sec: per_min / 60.0,
            last: Instant::now(),
        }
    }

    pub fn with_clock(capacity: f64, refill_per_sec: f64, now: Instant) -> Self {
        Self {
            capacity,
            tokens: capacity,
            refill_per_sec,
            last: now,
        }
    }

    fn refill(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        self.last = now;
    }

    pub fn try_acquire(&mut self, now: Instant, cost: f64) -> bool {
        self.refill(now);
        if self.tokens >= cost {
            self.tokens -= cost;
            true
        } else {
            false
        }
    }

    pub fn tokens(&mut self, now: Instant) -> f64 {
        self.refill(now);
        self.tokens
    }
}

#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    cap: Duration,
    attempt: u32,
    rng_state: u64,
}

impl Backoff {
    pub fn new(base: Duration, cap: Duration) -> Self {
        Self {
            base,
            cap: cap.max(base),
            attempt: 0,
            rng_state: 0x9E3779B97F4A7C15 ^ (std::process::id() as u64),
        }
    }

    pub fn next_delay(&mut self) -> Duration {
        let u = self.next_u64();
        self.next_delay_with(u)
    }

    pub fn next_delay_with(&mut self, u: u64) -> Duration {
        let mult = 1u32.checked_shl(self.attempt.min(30)).unwrap_or(1 << 30);
        let base_ms = self.base.as_millis() as u64;
        let ceiling_ms = base_ms
            .saturating_mul(mult as u64)
            .min(self.cap.as_millis() as u64);
        self.attempt = self.attempt.saturating_add(1);
        let ms = ((u >> 11) as f64 / (1u64 << 53) as f64 * ceiling_ms as f64).max(1.0) as u64;
        Duration::from_millis(ms.min(ceiling_ms))
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_allows_burst_then_denies() {
        let t0 = Instant::now();
        let mut b = TokenBucket::with_clock(3.0, 1.0, t0);
        assert!(b.try_acquire(t0, 1.0));
        assert!(b.try_acquire(t0, 1.0));
        assert!(b.try_acquire(t0, 1.0));
        assert!(!b.try_acquire(t0, 1.0));
    }

    #[test]
    fn bucket_refills_over_time() {
        let t0 = Instant::now();
        let mut b = TokenBucket::with_clock(2.0, 1.0, t0);
        assert!(b.try_acquire(t0, 2.0));
        assert!(!b.try_acquire(t0, 1.0));
        assert!(!b.try_acquire(t0 + Duration::from_millis(900), 1.0));
        assert!(b.try_acquire(t0 + Duration::from_millis(1100), 1.0));
        assert!(b.try_acquire(t0 + Duration::from_secs(4), 2.0));
    }

    #[test]
    fn bucket_caps_at_capacity() {
        let t0 = Instant::now();
        let mut b = TokenBucket::with_clock(2.0, 10.0, t0);
        assert!(b.try_acquire(t0 + Duration::from_secs(3600), 2.0));
        assert!(!b.try_acquire(t0 + Duration::from_secs(3600), 0.5));
    }

    #[test]
    fn backoff_grows_and_caps() {
        let mut bo = Backoff::new(Duration::from_millis(100), Duration::from_millis(800));
        let max_u = u64::MAX;
        let d1 = bo.next_delay_with(max_u);
        assert!(d1 <= Duration::from_millis(100) + Duration::from_millis(1));
        let d2 = bo.next_delay_with(max_u);
        assert!(d2 <= Duration::from_millis(200) + Duration::from_millis(1));
        let d4 = bo.next_delay_with(max_u);
        assert!(d4 <= Duration::from_millis(800) + Duration::from_millis(1));
        let d5 = bo.next_delay_with(max_u);
        assert!(d5 <= Duration::from_millis(800) + Duration::from_millis(1));
        assert_eq!(bo.attempt(), 4);
    }

    #[test]
    fn backoff_jitter_is_bounded_below() {
        let mut bo = Backoff::new(Duration::from_millis(100), Duration::from_millis(800));
        let d = bo.next_delay_with(0);
        assert_eq!(d, Duration::from_millis(1));
        for _ in 0..50 {
            let d = bo.next_delay();
            assert!(d >= Duration::from_millis(1));
            assert!(d <= Duration::from_millis(800));
        }
    }

    #[test]
    fn backoff_reset_restarts_sequence() {
        let mut bo = Backoff::new(Duration::from_millis(100), Duration::from_millis(1600));
        for _ in 0..5 {
            bo.next_delay();
        }
        bo.reset();
        assert_eq!(bo.attempt(), 0);
        let d = bo.next_delay_with(u64::MAX);
        assert!(d <= Duration::from_millis(100) + Duration::from_millis(1));
    }
}
