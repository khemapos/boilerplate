use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

use super::circuitbreaker::{CircuitBreaker, CircuitError};
use super::email::EmailService;
use super::retry::{retry, RetryConfig};
use super::sms::SmsService;
use super::telegram::TelegramService;

/// Resilient notifier that wraps email, SMS, and Telegram with
/// circuit breakers and retry-with-backoff.
///
/// All send methods are fire-and-forget: failures are logged and
/// silently absorbed so they don't block the request path.
pub struct ResilientNotifier {
    pub email: Arc<EmailService>,
    pub sms: Arc<SmsService>,
    pub telegram: Arc<TelegramService>,
    email_cb: CircuitBreaker,
    sms_cb: CircuitBreaker,
    telegram_cb: CircuitBreaker,
    retry_config: RetryConfig,
}

impl ResilientNotifier {
    pub fn new(
        email: Arc<EmailService>,
        sms: Arc<SmsService>,
        telegram: Arc<TelegramService>,
    ) -> Self {
        Self {
            email,
            sms,
            telegram,
            email_cb: CircuitBreaker::new("email", 5, Duration::from_secs(60)),
            sms_cb: CircuitBreaker::new("sms", 5, Duration::from_secs(60)),
            telegram_cb: CircuitBreaker::new("telegram", 5, Duration::from_secs(60)),
            retry_config: RetryConfig {
                max_retries: 2,
                initial_backoff: Duration::from_millis(500),
                max_backoff: Duration::from_secs(5),
                multiplier: 2.0,
                jitter: true,
            },
        }
    }

    /// Send an email with circuit breaker + retry.
    #[allow(dead_code)]
    pub async fn send_email(&self, to: &str, subject: &str, html: &str) {
        let to = to.to_string();
        let subject = subject.to_string();
        let html = html.to_string();
        let svc = self.email.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .email_cb
            .call(|| {
                let to = to.clone();
                let subject = subject.clone();
                let html = html.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let to = to.clone();
                        let subject = subject.clone();
                        let html = html.clone();
                        async move { svc.send_email(&to, &subject, &html).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => {}
            Err(CircuitError::Open(name)) => {
                warn!(service=%name, to=%to, "Email circuit open, skipping");
            }
            Err(CircuitError::Inner(e)) => {
                error!(to=%to, error=%e, "Email send failed after retries");
            }
        }
    }

    /// Send verification email with resilience.
    pub async fn send_verification(&self, to: &str, token: &str) {
        let to = to.to_string();
        let token = token.to_string();
        let svc = self.email.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .email_cb
            .call(|| {
                let to = to.clone();
                let token = token.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let to = to.clone();
                        let token = token.clone();
                        async move { svc.send_verification(&to, &token).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => {}
            Err(CircuitError::Open(name)) => {
                warn!(service=%name, "Verification email circuit open")
            }
            Err(CircuitError::Inner(e)) => error!(to=%to, error=%e, "Verification email failed"),
        }
    }

    /// Send password reset email with resilience.
    pub async fn send_password_reset(&self, to: &str, token: &str) {
        let to = to.to_string();
        let token = token.to_string();
        let svc = self.email.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .email_cb
            .call(|| {
                let to = to.clone();
                let token = token.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let to = to.clone();
                        let token = token.clone();
                        async move { svc.send_password_reset(&to, &token).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => {}
            Err(CircuitError::Open(name)) => {
                warn!(service=%name, "Password reset email circuit open")
            }
            Err(CircuitError::Inner(e)) => {
                error!(to=%to, error=%e, "Password reset email failed")
            }
        }
    }

    /// Send SMS OTP with circuit breaker + retry.
    pub async fn send_sms_otp(&self, phone: &str, code: &str) {
        let phone = phone.to_string();
        let code = code.to_string();
        let svc = self.sms.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .sms_cb
            .call(|| {
                let phone = phone.clone();
                let code = code.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let phone = phone.clone();
                        let code = code.clone();
                        async move { svc.send_otp(&phone, &code).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => {}
            Err(CircuitError::Open(name)) => {
                warn!(service=%name, "SMS circuit open, skipping")
            }
            Err(CircuitError::Inner(e)) => error!(phone=%phone, error=%e, "SMS OTP failed"),
        }
    }

    /// Send Telegram OTP with circuit breaker + retry.
    pub async fn send_telegram_otp(&self, phone: &str, code: &str) {
        let phone = phone.to_string();
        let code = code.to_string();
        let svc = self.telegram.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .telegram_cb
            .call(|| {
                let phone = phone.clone();
                let code = code.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let phone = phone.clone();
                        let code = code.clone();
                        async move { svc.send_otp(&phone, &code).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => {}
            Err(CircuitError::Open(name)) => {
                warn!(service=%name, "Telegram circuit open, skipping")
            }
            Err(CircuitError::Inner(e)) => {
                error!(phone=%phone, error=%e, "Telegram OTP failed")
            }
        }
    }

    /// Send Telegram alert message with circuit breaker + retry.
    pub async fn send_telegram_message(&self, chat_id: &str, text: &str) {
        let chat_id = chat_id.to_string();
        let text = text.to_string();
        let svc = self.telegram.clone();
        let cfg = self.retry_config.clone();

        let result = self
            .telegram_cb
            .call(|| {
                let chat_id = chat_id.clone();
                let text = text.clone();
                let svc = svc.clone();
                let cfg = cfg.clone();
                async move {
                    retry(cfg, || {
                        let svc = svc.clone();
                        let chat_id = chat_id.clone();
                        let text = text.clone();
                        async move { svc.send_message(&chat_id, &text).await }
                    })
                    .await
                }
            })
            .await;

        match result {
            Ok(()) => info!("Telegram alert sent"),
            Err(CircuitError::Open(name)) => warn!(service=%name, "Telegram alert circuit open"),
            Err(CircuitError::Inner(e)) => error!(error=%e, "Telegram alert failed"),
        }
    }
}
