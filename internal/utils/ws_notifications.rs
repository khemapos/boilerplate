use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tokio_stream::wrappers::BroadcastStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;
use tracing::{error, info, warn};

use super::broadcaster::{BroadcastNotification, NotificationBroadcaster};

/// JSON payload sent to WebSocket clients.
#[derive(Serialize)]
struct WsNotification {
    id: String,
    company_id: String,
    branch_id: String,
    r#type: String,
    title: String,
    body: String,
    is_read: bool,
    created_at: String,
}

impl From<BroadcastNotification> for WsNotification {
    fn from(b: BroadcastNotification) -> Self {
        Self {
            id: b.id,
            company_id: b.company_id,
            branch_id: b.branch_id,
            r#type: b.r#type,
            title: b.title,
            body: b.body,
            is_read: false,
            created_at: b.created_at.to_rfc3339(),
        }
    }
}

/// Handle a WebSocket notification stream after the handshake is complete.
///
/// Subscribes to the broadcaster for the given branch and forwards all
/// notifications as JSON over WebSocket. Handles ping/pong keep-alive
/// and graceful close.
pub async fn handle_ws_stream<S>(
    ws: WebSocketStream<S>,
    company_id: String,
    branch_id: String,
    broadcaster: Arc<NotificationBroadcaster>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (mut ws_tx, mut ws_rx) = ws.split();

    // Subscribe to broadcast channel
    let rx = broadcaster.subscribe(&company_id, &branch_id).await;
    let mut broadcast_stream = BroadcastStream::new(rx);

    // Send initial "connected" message
    let connected_msg = serde_json::json!({
        "event": "connected",
        "company_id": company_id,
        "branch_id": branch_id,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    });
    let _ = ws_tx.send(Message::Text(connected_msg.to_string())).await;

    loop {
        tokio::select! {
            // Forward broadcast notifications → WebSocket
            Some(result) = broadcast_stream.next() => {
                match result {
                    Ok(notification) => {
                        let ws_notif = WsNotification::from(notification);
                        match serde_json::to_string(&ws_notif) {
                            Ok(json) => {
                                if ws_tx.send(Message::Text(json)).await.is_err() {
                                    break; // client disconnected
                                }
                            }
                            Err(e) => {
                                error!(error = %e, "Failed to serialize notification");
                            }
                        }
                    }
                    Err(err) => {
                        warn!(error = %err, "Broadcast stream error");
                    }
                }
            }

            // Handle incoming WebSocket frames (ping/pong, close)
            Some(msg) = ws_rx.next() => {
                match msg {
                    Ok(Message::Ping(data)) => {
                        let _ = ws_tx.send(Message::Pong(data)).await;
                    }
                    Ok(Message::Close(_)) => {
                        info!(
                            company_id = %company_id,
                            branch_id = %branch_id,
                            "WebSocket client disconnected"
                        );
                        break;
                    }
                    Err(e) => {
                        warn!(error = %e, "WebSocket error");
                        break;
                    }
                    _ => {} // ignore text/binary from client
                }
            }

            else => break,
        }
    }

    info!(
        company_id = %company_id,
        branch_id = %branch_id,
        "WebSocket notification stream ended"
    );
}

/// Parse query parameters from a URI string.
pub fn parse_query_params(uri: &str) -> std::collections::HashMap<String, String> {
    let mut params = std::collections::HashMap::new();
    if let Some(query) = uri.split('?').nth(1) {
        for pair in query.split('&') {
            let mut kv = pair.splitn(2, '=');
            if let (Some(key), Some(value)) = (kv.next(), kv.next()) {
                params.insert(key.to_string(), urldecode(value));
            }
        }
    }
    params
}

/// Simple percent-decode.
fn urldecode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    result
}
