use std::sync::Arc;

use sqlx::PgPool;

use crate::internal::utils::broadcaster::NotificationBroadcaster;
use crate::internal::utils::eventbus::EventBus;
use crate::internal::utils::webhook::WebhookManager;

/// Register all event bus handlers:
/// - Webhook dispatch (HTTP POST to registered endpoints)
pub async fn register_all(
    event_bus: &EventBus,
    _database: &PgPool,
    _broadcaster: &Arc<NotificationBroadcaster>,
    webhook_mgr: &Arc<WebhookManager>,
) {
    register_webhook_handlers(event_bus, webhook_mgr).await;
}

// ─── Webhook dispatch handlers ──────────────────────────────────

async fn register_webhook_handlers(event_bus: &EventBus, webhook_mgr: &Arc<WebhookManager>) {
    // Events that trigger webhook dispatch
    let webhook_events = [
        "user.registered",
        "user.deleted",
        "user.password_changed",
        "user.password_reset",
    ];

    for event_name in &webhook_events {
        let wh = webhook_mgr.clone();
        let name = event_name.to_string();
        event_bus
            .on(event_name, move |payload| {
                tracing::info!(event = %name, payload = %payload, "event fired");
                let data: serde_json::Value =
                    serde_json::from_str(&payload.to_string()).unwrap_or_default();
                wh.dispatch(&name, data);
            })
            .await;
    }

    // Debug-level handlers for frequent or lower-priority events
    for event in &["user.login", "user.logout"] {
        let e = event.to_string();
        event_bus
            .on(event, move |payload| {
                tracing::debug!(event = %e, payload = %payload, "event fired");
            })
            .await;
    }
}
