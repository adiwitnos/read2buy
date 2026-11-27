use moka::sync::Cache;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    sync::Arc,
    time::Duration,
};

#[derive(Clone)]
pub struct RateLimiter {
    buckets: Cache<String, Arc<AtomicU64>>,
}

impl RateLimiter {
    pub fn new(window_secs: u64) -> Self {
        Self {
            buckets: Cache::builder()
                .max_capacity(50_000)
                .time_to_live(Duration::from_secs(window_secs))
                .build(),
        }
    }

    /// Returns `true` if request is within `max_attempts`, `false` if throttled.
    pub fn allow(&self, key: &str, max_attempts: u64) -> bool {
        let counter = self
            .buckets
            .get_with(key.to_string(), || Arc::new(AtomicU64::new(0)));
        let current = counter.fetch_add(1, Ordering::Relaxed) + 1;
        current <= max_attempts
    }
}
