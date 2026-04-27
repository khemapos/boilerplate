use reqwest::Client;
use tracing::{error, info};

/// Telegram service for sending verification OTPs via Gateway API or Bot API.
pub struct TelegramService {
    client: Client,
    gateway_token: String,
    bot_token: String,
}

impl TelegramService {
    pub fn new(gateway_token: &str, bot_token: &str) -> Self {
        Self {
            client: Client::new(),
            gateway_token: gateway_token.to_string(),
            bot_token: bot_token.to_string(),
        }
    }

    pub fn is_gateway_configured(&self) -> bool {
        !self.gateway_token.is_empty()
    }

    pub fn is_bot_configured(&self) -> bool {
        !self.bot_token.is_empty()
    }

    /// Send a verification OTP via Telegram Gateway API (requires phone number).
    /// Falls back to logging if not configured.
    pub async fn send_otp(&self, phone: &str, code: &str) -> Result<(), String> {
        if !self.is_gateway_configured() {
            info!(phone, "[telegram-dry-run] OTP not sent (no gateway token)");
            return Ok(());
        }

        let body = serde_json::json!({
            "phone_number": phone,
            "code": code,
            "ttl": 300
        });

        let resp = self
            .client
            .post("https://gatewayapi.telegram.org/sendVerificationMessage")
            .header("Authorization", format!("Bearer {}", self.gateway_token))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            error!(%status, body = %text, "Telegram Gateway API error");
            return Err(format!("Telegram Gateway error: {} {}", status, text));
        }

        info!(phone, "Telegram OTP sent via Gateway API");
        Ok(())
    }

    /// Send a verification OTP via Telegram Bot API (requires chat_id).
    /// Used as fallback when user has no phone number but has linked Telegram.
    pub async fn send_otp_via_bot(&self, chat_id: &str, code: &str) -> Result<(), String> {
        if !self.is_bot_configured() {
            info!(chat_id, "[telegram-dry-run] OTP not sent (no bot token)");
            return Ok(());
        }

        let message = format!(
            "🔐 Your verification code is: *{}*\n\nThis code expires in 5 minutes.",
            code
        );

        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.bot_token);

        let body = serde_json::json!({
            "chat_id": chat_id,
            "text": message,
            "parse_mode": "Markdown"
        });

        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            error!(%status, body = %text, "Telegram Bot API error");
            return Err(format!("Telegram Bot API error: {} {}", status, text));
        }

        info!(chat_id, "Telegram OTP sent via Bot API");
        Ok(())
    }

    /// Send an arbitrary message via Telegram Bot API.
    /// Used by ResilientNotifier for admin alerts.
    pub async fn send_message(&self, chat_id: &str, text: &str) -> Result<(), String> {
        if !self.is_bot_configured() {
            info!(
                chat_id,
                "[telegram-dry-run] Message not sent (no bot token)"
            );
            return Ok(());
        }

        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.bot_token);

        let body = serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "Markdown"
        });

        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body_text = resp.text().await.unwrap_or_default();
            error!(%status, body = %body_text, "Telegram Bot API error");
            return Err(format!("Telegram Bot API error: {} {}", status, body_text));
        }

        Ok(())
    }
}
