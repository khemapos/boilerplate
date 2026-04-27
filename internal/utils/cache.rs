use std::time::{Duration, Instant};

use dashmap::DashMap;

use crate::internal::utils::cache_trait::CacheBackend;

/// In-memory TTL cache backed by DashMap.
///
/// Used for password reset tokens, Telegram OTP codes, JWT blacklist,
/// rate-limit counters, and login attempt tracking.
///
/// **Important**: This cache is process-local and not shared across instances.
/// For horizontal scaling, set `REDIS_URL` to use the Redis backend.
pub struct MemoryCache {
    store: DashMap<String, (String, Instant)>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            store: DashMap::new(),
        }
    }

    /// Remove all expired entries from the cache.
    pub fn purge_expired(&self) {
        let now = Instant::now();
        self.store.retain(|_, (_, expires_at)| now < *expires_at);
    }
}

#[async_trait::async_trait]
impl CacheBackend for MemoryCache {
    async fn set(&self, key: &str, value: &str, ttl: Duration) {
        self.store
            .insert(key.to_string(), (value.to_string(), Instant::now() + ttl));
    }

    async fn get(&self, key: &str) -> Option<String> {
        let entry = self.store.get(key)?;
        let (val, expires_at) = entry.value();
        if Instant::now() > *expires_at {
            drop(entry);
            self.store.remove(key);
            return None;
        }
        Some(val.clone())
    }

    async fn exists(&self, key: &str) -> bool {
        self.get(key).await.is_some()
    }

    async fn increment(&self, key: &str, ttl: Duration) -> u32 {
        let now = Instant::now();
        let mut entry = self
            .store
            .entry(key.to_string())
            .or_insert_with(|| ("0".to_string(), now + ttl));
        let (ref mut val, ref expires_at) = *entry;
        if now > *expires_at {
            *val = "1".to_string();
            *entry = ("1".to_string(), now + ttl);
            return 1;
        }
        let count: u32 = val.parse().unwrap_or(0) + 1;
        *val = count.to_string();
        count
    }

    async fn delete(&self, key: &str) {
        self.store.remove(key);
    }
}

/// Spawn a background task that periodically purges expired cache entries.
pub fn spawn_cleanup_task(cache: std::sync::Arc<MemoryCache>, interval_secs: u64) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(interval_secs));
        loop {
            interval.tick().await;
            cache.purge_expired();
        }
    });
}
