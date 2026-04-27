#[cfg(feature = "redis")]
#[allow(clippy::module_inception)]
pub mod redis_cache {
    use std::time::Duration;

    use redis::AsyncCommands;
    use tracing::{error, info};

    use crate::internal::utils::cache_trait::CacheBackend;

    /// Redis-backed cache for multi-instance deployments.
    ///
    /// Uses a multiplexed connection (auto-reconnect, pipelining).
    /// Enable via `REDIS_URL` env var and `--features redis`.
    pub struct RedisCache {
        conn: tokio::sync::Mutex<redis::aio::MultiplexedConnection>,
    }

    impl RedisCache {
        pub async fn new(redis_url: &str) -> Result<Self, redis::RedisError> {
            let client = redis::Client::open(redis_url)?;
            let conn = client.get_multiplexed_async_connection().await?;
            info!("Connected to Redis");
            Ok(Self {
                conn: tokio::sync::Mutex::new(conn),
            })
        }
    }

    #[async_trait::async_trait]
    impl CacheBackend for RedisCache {
        async fn set(&self, key: &str, value: &str, ttl: Duration) {
            let mut conn = self.conn.lock().await;
            let ttl_secs = ttl.as_secs().max(1);
            if let Err(e) = conn.set_ex::<_, _, ()>(key, value, ttl_secs).await {
                error!(key, error = %e, "Redis SET failed");
            }
        }

        async fn get(&self, key: &str) -> Option<String> {
            let mut conn = self.conn.lock().await;
            match conn.get::<_, Option<String>>(key).await {
                Ok(val) => val,
                Err(e) => {
                    error!(key, error = %e, "Redis GET failed");
                    None
                }
            }
        }

        async fn exists(&self, key: &str) -> bool {
            let mut conn = self.conn.lock().await;
            match conn.exists::<_, bool>(key).await {
                Ok(v) => v,
                Err(e) => {
                    error!(key, error = %e, "Redis EXISTS failed");
                    false
                }
            }
        }

        async fn increment(&self, key: &str, ttl: Duration) -> u32 {
            let mut conn = self.conn.lock().await;
            let ttl_secs = ttl.as_secs().max(1) as i64;

            // INCR + EXPIRE in a pipeline
            let result: Result<(i64, bool), redis::RedisError> = redis::pipe()
                .atomic()
                .incr(key, 1i64)
                .expire(key, ttl_secs)
                .query_async(&mut *conn)
                .await;

            match result {
                Ok((count, _)) => count.max(0) as u32,
                Err(e) => {
                    error!(key, error = %e, "Redis INCR failed");
                    0
                }
            }
        }

        async fn delete(&self, key: &str) {
            let mut conn = self.conn.lock().await;
            if let Err(e) = conn.del::<_, ()>(key).await {
                error!(key, error = %e, "Redis DEL failed");
            }
        }
    }
}
