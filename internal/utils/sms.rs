use reqwest::Client;
use tracing::{error, info};

/// Plasgate SMS service for sending OTP codes.
pub struct SmsService {
    client: Client,
    private_key: String,
    secret_key: String,
    sender: String,
}

impl SmsService {
    pub fn new(private_key: &str, secret_key: &str, sender: &str) -> Self {
        Self {
            client: Client::new(),
            private_key: private_key.to_string(),
            secret_key: secret_key.to_string(),
            sender: sender.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.private_key.is_empty() && !self.secret_key.is_empty()
    }

    /// Send an SMS OTP via Plasgate. Falls back to logging if not configured.
    pub async fn send_otp(&self, phone: &str, code: &str) -> Result<(), String> {
        let message = format!(
            "Your verification code is: {}. It expires in 5 minutes.",
            code
        );

        if !self.is_configured() {
            info!(phone, "[sms-dry-run] OTP not sent (no API key)");
            return Ok(());
        }

        let url = format!(
            "https://cloudapi.plasgate.com/rest/send?private_key={}",
            self.private_key
        );

        let body = serde_json::json!({
            "sender": self.sender,
            "to": phone,
            "content": message
        });

        let resp = self
            .client
            .post(&url)
            .header("X-Secret", &self.secret_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            error!(%status, body = %text, "Plasgate API error");
            return Err(format!("Plasgate error: {} {}", status, text));
        }

        info!(phone, "SMS OTP sent via Plasgate");
        Ok(())
    }
}
