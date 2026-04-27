use std::time::Duration;

/// Shared cache interface for both in-memory and Redis backends.
///
/// All methods are async to support the Redis backend. The in-memory
/// backend simply wraps sync operations in `async`.
#[async_trait::async_trait]
pub trait CacheBackend: Send + Sync {
    /// Insert a key-value pair with a TTL.
    async fn set(&self, key: &str, value: &str, ttl: Duration);

    /// Get a value if it exists and hasn't expired.
    async fn get(&self, key: &str) -> Option<String>;

    /// Check if a key exists and hasn't expired.
    async fn exists(&self, key: &str) -> bool {
        self.get(key).await.is_some()
    }

    /// Increment a counter with TTL. Returns the new count.
    /// On first call, initializes to 1 with the given TTL.
    /// On subsequent calls, increments and keeps the original expiry.
    async fn increment(&self, key: &str, ttl: Duration) -> u32;

    /// Remove a key.
    async fn delete(&self, key: &str);
}
