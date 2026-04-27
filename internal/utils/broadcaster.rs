use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tracing::{debug, info};

/// A notification payload broadcast over real-time channels.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BroadcastNotification {
    pub id: String,
    pub company_id: String,
    pub branch_id: String,
    pub r#type: String,
    pub title: String,
    pub body: String,
    /// The originating gRPC request ID, if available.
    /// Allows clients to correlate WS notifications to API calls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Fan-out broadcaster for real-time notification streaming.
///
/// Uses tokio broadcast channels keyed by `company_id:branch_id`.
/// Channels are lazily created on first subscriber and cleaned up
/// when they have zero subscribers.
///
/// When Redis is enabled, notifications are also published to
/// `notifications:{company_id}:{branch_id}` channels so other
/// server instances can fan them out to their local subscribers.
pub struct NotificationBroadcaster {
    /// Map of "company_id:branch_id" → broadcast sender
    channels: RwLock<HashMap<String, broadcast::Sender<BroadcastNotification>>>,
    /// Max buffer per channel
    channel_capacity: usize,
    /// Optional Redis connection for multi-instance pub/sub
    #[cfg(feature = "redis")]
    redis: Option<RwLock<redis::aio::MultiplexedConnection>>,
}

impl NotificationBroadcaster {
    /// Create a new in-memory-only broadcaster.
    pub fn new(channel_capacity: usize) -> Arc<Self> {
        Arc::new(Self {
            channels: RwLock::new(HashMap::new()),
            channel_capacity,
            #[cfg(feature = "redis")]
            redis: None,
        })
    }

    /// Create a broadcaster with Redis pub/sub for multi-instance deployments.
    #[cfg(feature = "redis")]
    pub async fn with_redis(
        channel_capacity: usize,
        redis_url: &str,
    ) -> Result<Arc<Self>, redis::RedisError> {
        let client = redis::Client::open(redis_url)?;
        let conn = client.get_multiplexed_async_connection().await?;
        info!("NotificationBroadcaster connected to Redis for pub/sub");

        let broadcaster = Arc::new(Self {
            channels: RwLock::new(HashMap::new()),
            channel_capacity,
            redis: Some(RwLock::new(conn)),
        });

        // Spawn a Redis subscription listener that feeds into local broadcast
        Self::spawn_redis_listener(broadcaster.clone(), redis_url).await?;

        Ok(broadcaster)
    }

    /// Subscribe to notifications for a specific branch.
    /// Returns a broadcast receiver.
    pub async fn subscribe(
        &self,
        company_id: &str,
        branch_id: &str,
    ) -> broadcast::Receiver<BroadcastNotification> {
        let key = format!("{}:{}", company_id, branch_id);
        let mut map = self.channels.write().await;
        let tx = map.entry(key.clone()).or_insert_with(|| {
            debug!(channel = %key, "creating notification channel");
            let (tx, _) = broadcast::channel(self.channel_capacity);
            tx
        });
        tx.subscribe()
    }

    /// Broadcast a notification to all connected subscribers for a branch.
    /// Returns the number of local receivers that received the message.
    ///
    /// When Redis is enabled, also publishes to the Redis channel so
    /// other server instances can pick it up.
    #[allow(dead_code)]
    pub async fn broadcast(&self, notification: BroadcastNotification) -> usize {
        let key = format!("{}:{}", notification.company_id, notification.branch_id);

        // Publish to Redis for cross-instance fan-out
        #[cfg(feature = "redis")]
        {
            if let Some(redis_lock) = &self.redis {
                let redis_key = format!("notifications:{}", key);
                if let Ok(payload) = serde_json::to_string(&notification) {
                    let mut conn = redis_lock.write().await;
                    if let Err(e) = redis::cmd("PUBLISH")
                        .arg(&redis_key)
                        .arg(&payload)
                        .query_async::<i64>(&mut *conn)
                        .await
                    {
                        tracing::warn!(error = %e, channel = %redis_key, "Redis PUBLISH failed");
                    } else {
                        debug!(channel = %redis_key, "published notification to Redis");
                    }
                }
            }
        }

        // Local in-memory fan-out
        let map = self.channels.read().await;
        if let Some(tx) = map.get(&key) {
            match tx.send(notification) {
                Ok(n) => {
                    debug!(channel = %key, receivers = n, "notification broadcast");
                    n
                }
                Err(_) => 0, // no receivers connected
            }
        } else {
            0
        }
    }

    /// Broadcast locally only (used by Redis listener to avoid re-publishing).
    #[allow(dead_code)]
    fn broadcast_local(&self, notification: BroadcastNotification) {
        let key = format!("{}:{}", notification.company_id, notification.branch_id);
        // Use try_read to avoid deadlocks in the listener task
        if let Ok(map) = self.channels.try_read() {
            if let Some(tx) = map.get(&key) {
                let _ = tx.send(notification);
            }
        }
    }

    /// Clean up channels with zero subscribers (call periodically).
    pub async fn cleanup_empty_channels(&self) {
        let mut map = self.channels.write().await;
        let before = map.len();
        map.retain(|key, tx| {
            if tx.receiver_count() == 0 {
                debug!(channel = %key, "removing empty notification channel");
                false
            } else {
                true
            }
        });
        let removed = before - map.len();
        if removed > 0 {
            info!(
                removed = removed,
                remaining = map.len(),
                "cleaned up notification channels"
            );
        }
    }

    /// Shut down the broadcaster — drops all channels, closing WS send loops.
    pub async fn shutdown(&self) {
        let mut map = self.channels.write().await;
        let count = map.len();
        map.clear();
        info!(
            channels = count,
            "NotificationBroadcaster shut down — all channels dropped"
        );
    }

    /// Get the number of active channels.
    #[allow(dead_code)]
    pub async fn channel_count(&self) -> usize {
        self.channels.read().await.len()
    }

    /// Spawn a background task that subscribes to Redis pub/sub and
    /// forwards incoming messages to local broadcast channels.
    #[cfg(feature = "redis")]
    async fn spawn_redis_listener(
        broadcaster: Arc<Self>,
        redis_url: &str,
    ) -> Result<(), redis::RedisError> {
        let client = redis::Client::open(redis_url)?;
        let mut pubsub = client.get_async_pubsub().await?;

        // Subscribe to all notification channels using pattern
        pubsub.psubscribe("notifications:*").await?;
        info!("Redis pub/sub listener started for notifications:*");

        tokio::spawn(async move {
            use futures_util::StreamExt;

            let mut stream = pubsub.on_message();
            while let Some(msg) = stream.next().await {
                let payload: String = match msg.get_payload() {
                    Ok(p) => p,
                    Err(_) => continue,
                };

                match serde_json::from_str::<BroadcastNotification>(&payload) {
                    Ok(notification) => {
                        broadcaster.broadcast_local(notification);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "failed to parse Redis notification payload");
                    }
                }
            }

            tracing::warn!("Redis pub/sub listener exited");
        });

        Ok(())
    }
}
