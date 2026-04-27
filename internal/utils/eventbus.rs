use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, error};

/// Boxed async event handler.
pub type EventHandler = Arc<dyn Fn(serde_json::Value) + Send + Sync>;

/// In-process publish/subscribe event bus.
///
/// ```ignore
/// let bus = EventBus::new();
/// bus.on("user.registered", |payload| {
///     let email = payload["email"].as_str().unwrap_or_default();
///     tracing::info!("sending welcome email to {email}");
/// }).await;
/// bus.emit("user.registered", serde_json::json!({"email": "a@b.com"})).await;
/// ```
pub struct EventBus {
    handlers: RwLock<HashMap<String, Vec<EventHandler>>>,
}

impl EventBus {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            handlers: RwLock::new(HashMap::new()),
        })
    }

    /// Subscribe a handler to the given event.
    pub async fn on<F>(&self, event: &str, handler: F)
    where
        F: Fn(serde_json::Value) + Send + Sync + 'static,
    {
        let mut map = self.handlers.write().await;
        map.entry(event.to_string())
            .or_default()
            .push(Arc::new(handler));
    }

    /// Emit an event asynchronously — handlers run in separate tasks.
    pub async fn emit(&self, event: &str, payload: serde_json::Value) {
        let handlers = {
            let map = self.handlers.read().await;
            match map.get(event) {
                Some(hs) => hs.clone(),
                None => return,
            }
        };

        debug!(event = %event, handlers = handlers.len(), "event emitted");

        for handler in handlers {
            let payload = payload.clone();
            let event_name = event.to_string();
            tokio::spawn(async move {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handler(payload);
                }));
                if let Err(e) = result {
                    error!(event = %event_name, error = ?e, "event handler panicked");
                }
            });
        }
    }

    /// Emit and wait for all handlers to complete.
    #[allow(dead_code)]
    pub async fn emit_sync(&self, event: &str, payload: serde_json::Value) {
        let handlers = {
            let map = self.handlers.read().await;
            match map.get(event) {
                Some(hs) => hs.clone(),
                None => return,
            }
        };

        let mut tasks = Vec::new();
        for handler in handlers {
            let payload = payload.clone();
            let event_name = event.to_string();
            tasks.push(tokio::spawn(async move {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handler(payload);
                }));
                if let Err(e) = result {
                    error!(event = %event_name, error = ?e, "event handler panicked");
                }
            }));
        }

        for task in tasks {
            let _ = task.await;
        }
    }
}

// ── Standard Event Names ──────────────────────────────────────────────────

pub const EVENT_USER_REGISTERED: &str = "user.registered";
pub const EVENT_USER_LOGIN: &str = "user.login";
pub const EVENT_USER_LOGOUT: &str = "user.logout";
pub const EVENT_USER_DELETED: &str = "user.deleted";
pub const EVENT_PASSWORD_RESET: &str = "user.password_reset";
pub const EVENT_PASSWORD_CHANGED: &str = "user.password_changed";
pub const EVENT_2FA_ENABLED: &str = "user.2fa_enabled";
pub const EVENT_2FA_DISABLED: &str = "user.2fa_disabled";
pub const EVENT_COMPANY_CREATED: &str = "company.created";
pub const EVENT_COMPANY_UPDATED: &str = "company.updated";
pub const EVENT_COMPANY_DELETED: &str = "company.deleted";
pub const EVENT_COMPANY_RESTORED: &str = "company.restored";
pub const EVENT_BRANCH_CREATED: &str = "branch.created";
pub const EVENT_BRANCH_UPDATED: &str = "branch.updated";
pub const EVENT_BRANCH_DELETED: &str = "branch.deleted";
pub const EVENT_BRANCH_RESTORED: &str = "branch.restored";
pub const EVENT_BRANCH_CLONED: &str = "branch.cloned";
pub const EVENT_MEMBER_ADDED: &str = "member.added";
pub const EVENT_MEMBER_REMOVED: &str = "member.removed";
pub const EVENT_MEMBER_ROLE_UPDATED: &str = "member.role_updated";
pub const EVENT_MEMBER_PASSWORD_RESET: &str = "member.password_reset";
pub const EVENT_MEMBER_BULK_UPDATED: &str = "member.bulk_updated";
pub const EVENT_CONTEXT_SWITCHED: &str = "context.switched";
pub const EVENT_PAYMENT_COMPLETED: &str = "payment.completed";
pub const EVENT_SUBSCRIPTION_CREATED: &str = "subscription.created";
pub const EVENT_SUBSCRIPTION_RENEWED: &str = "subscription.renewed";
pub const EVENT_COUPON_CREATED: &str = "coupon.created";
pub const EVENT_COUPON_DEACTIVATED: &str = "coupon.deactivated";
pub const EVENT_COUPON_REDEEMED: &str = "coupon.redeemed";
pub const EVENT_USER_BANNED: &str = "user.banned";
pub const EVENT_USER_UNBANNED: &str = "user.unbanned";
pub const EVENT_USER_ROLE_CHANGED: &str = "user.role_changed";
pub const EVENT_FEATURE_FLAG_SET: &str = "feature_flag.set";
pub const EVENT_FEATURE_FLAG_DELETED: &str = "feature_flag.deleted";
pub const EVENT_SESSIONS_REVOKED: &str = "sessions.revoked";
pub const EVENT_SUBSCRIPTION_EXPIRED: &str = "subscription.expired";
