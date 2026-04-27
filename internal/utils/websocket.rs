use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{mpsc, RwLock};
use tracing::{error, info};

/// A message broadcast to connected WebSocket clients.
#[derive(Debug, Clone, Serialize)]
pub struct WsMessage {
    pub event: String,
    pub data: serde_json::Value,
    pub timestamp: String,
}

/// A connected client handle — send bytes through its channel.
#[derive(Debug)]
struct WsClient {
    id: u64,
    channel: String,
    tx: mpsc::UnboundedSender<Vec<u8>>,
}

/// Hub that manages WebSocket client subscriptions and broadcasting.
/// Clients subscribe to "channels" (e.g. "user:123", "branch:456:orders").
pub struct WebSocketHub {
    clients: Arc<RwLock<HashMap<String, Vec<WsClient>>>>,
    next_id: Arc<std::sync::atomic::AtomicU64>,
}

impl WebSocketHub {
    pub fn new() -> Self {
        Self {
            clients: Arc::new(RwLock::new(HashMap::new())),
            next_id: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    /// Subscribe a client to a channel. Returns (client_id, receiver).
    /// The receiver yields serialized JSON messages.
    pub async fn subscribe(&self, channel: &str) -> (u64, mpsc::UnboundedReceiver<Vec<u8>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let id = self
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        let client = WsClient {
            id,
            channel: channel.to_string(),
            tx,
        };

        let mut clients = self.clients.write().await;
        clients.entry(channel.to_string()).or_default().push(client);

        info!(channel = %channel, client_id = id, "WebSocket client subscribed");
        (id, rx)
    }

    /// Unsubscribe a client by ID and channel.
    pub async fn unsubscribe(&self, channel: &str, client_id: u64) {
        let mut clients = self.clients.write().await;
        if let Some(list) = clients.get_mut(channel) {
            list.retain(|c| c.id != client_id);
            if list.is_empty() {
                clients.remove(channel);
            }
        }
        info!(channel = %channel, client_id, "WebSocket client unsubscribed");
    }

    /// Broadcast an event to all clients on a channel.
    pub async fn broadcast(&self, channel: &str, event: &str, data: serde_json::Value) {
        let msg = WsMessage {
            event: event.to_string(),
            data,
            timestamp: Utc::now().to_rfc3339(),
        };

        let payload = match serde_json::to_vec(&msg) {
            Ok(p) => p,
            Err(e) => {
                error!(error = %e, "Failed to serialize WebSocket message");
                return;
            }
        };

        let clients = self.clients.read().await;
        if let Some(list) = clients.get(channel) {
            let mut delivered = 0u32;
            for client in list {
                if client.tx.send(payload.clone()).is_ok() {
                    delivered += 1;
                }
            }
            if delivered > 0 {
                info!(channel = %channel, event = %event, clients = delivered, "📡 Broadcast sent");
            }
        }
    }

    /// Get the number of connected clients on a channel.
    pub async fn connection_count(&self, channel: &str) -> usize {
        let clients = self.clients.read().await;
        clients.get(channel).map(|l| l.len()).unwrap_or(0)
    }

    /// Get total connected clients across all channels.
    pub async fn total_connections(&self) -> usize {
        let clients = self.clients.read().await;
        clients.values().map(|l| l.len()).sum()
    }
}

impl Default for WebSocketHub {
    fn default() -> Self {
        Self::new()
    }
}
