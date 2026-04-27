use std::sync::Arc;

use chrono::Utc;

use super::notifier::ResilientNotifier;

/// Pre-built Telegram alert templates for server events.
/// Fire-and-forget: all sends go through background tasks with circuit breaker + retry.
pub struct AlertHelper {
    notifier: Arc<ResilientNotifier>,
    chat_id: String,
}

impl AlertHelper {
    pub fn new(notifier: Arc<ResilientNotifier>, chat_id: &str) -> Self {
        Self {
            notifier,
            chat_id: chat_id.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.chat_id.is_empty()
    }

    /// Fire-and-forget send via a background task (with circuit breaker + retry).
    fn send(&self, message: String) {
        if !self.is_configured() {
            return;
        }
        let notifier = self.notifier.clone();
        let chat_id = self.chat_id.clone();
        tokio::spawn(async move {
            notifier.send_telegram_message(&chat_id, &message).await;
        });
    }

    /// Alert for server errors.
    #[allow(dead_code)]
    pub fn server_error(&self, endpoint: &str, err_msg: &str) {
        let now = Utc::now().format("%H:%M:%S");
        self.send(format!(
            "🔴 *Server Error*\n\n📍 Endpoint: `{endpoint}`\n❌ Error: `{err_msg}`\n📅 Time: `{now}`"
        ));
    }

    /// Alert when a user is banned/unbanned.
    #[allow(dead_code)]
    pub fn user_banned(&self, admin_id: &str, target_id: &str, banned: bool) {
        let action = if banned {
            "🚫 *User Banned*"
        } else {
            "✅ *User Unbanned*"
        };
        let now = Utc::now().format("%H:%M:%S");
        self.send(format!(
            "{action}\n\n👮 Admin: `{admin_id}`\n👤 Target: `{target_id}`\n📅 Time: `{now}`"
        ));
    }

    /// Alert for security events (rate limit breaches, HIBP hits, etc).
    #[allow(dead_code)]
    pub fn security_event(&self, event: &str, details: &str) {
        let now = Utc::now().format("%H:%M:%S");
        self.send(format!(
            "⚠️ *Security Alert*\n\n🔒 Event: `{event}`\n📝 Details: `{details}`\n📅 Time: `{now}`"
        ));
    }

    /// Notify server startup.
    pub fn startup(&self, port: &str, env: &str) {
        let now = Utc::now().format("%H:%M:%S");
        self.send(format!(
            "🚀 *Server Started*\n\n🔌 Port: `{port}`\n🌍 Mode: `{env}`\n📅 Time: `{now}`"
        ));
    }

    /// Notify server shutdown (synchronous — must complete before exit).
    pub async fn shutdown(&self) {
        if !self.is_configured() {
            return;
        }
        let now = Utc::now().format("%H:%M:%S");
        let msg = format!("🛑 *Server Shutdown*\n\n📅 Time: `{now}`");
        self.notifier
            .send_telegram_message(&self.chat_id, &msg)
            .await;
    }
}
