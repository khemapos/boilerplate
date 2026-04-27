use reqwest::Client;
use tracing::{error, info};

/// Resend email service.
pub struct EmailService {
    client: Client,
    api_key: String,
    from_email: String,
    from_name: String,
    frontend_url: String,
}

impl EmailService {
    pub fn new(api_key: &str, from_email: &str, from_name: &str, frontend_url: &str) -> Self {
        Self {
            client: Client::new(),
            api_key: api_key.to_string(),
            from_email: from_email.to_string(),
            from_name: from_name.to_string(),
            frontend_url: frontend_url.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.api_key.is_empty()
    }
    /// Send an email via Resend API. Falls back to logging if not configured.
    pub async fn send_email(&self, to: &str, subject: &str, html: &str) -> Result<(), String> {
        if !self.is_configured() {
            info!(to, subject, "[email-dry-run] email not sent (no API key)");
            return Ok(());
        }

        let from = format!("{} <{}>", self.from_name, self.from_email);

        let body = serde_json::json!({
            "from": from,
            "to": [to],
            "subject": subject,
            "html": html
        });

        let resp = self
            .client
            .post("https://api.resend.com/emails")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            error!(%status, body = %text, "Resend API error");
            return Err(format!("Resend API error: {} {}", status, text));
        }

        info!(to, subject, "Email sent via Resend");
        Ok(())
    }

    /// Send a password reset email.
    pub async fn send_password_reset(&self, to: &str, reset_token: &str) -> Result<(), String> {
        let reset_url = format!("{}/reset-password?token={}", self.frontend_url, reset_token);

        let html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1.0"><title>Reset Your Password</title></head>
<body style="margin:0;padding:0;background-color:#0f172a;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,'Helvetica Neue',Arial,sans-serif;">
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="min-height:100vh;">
<tr><td align="center" style="padding:40px 20px;">
<table role="presentation" width="100%" style="max-width:480px;" cellspacing="0" cellpadding="0">
<tr><td style="background:#1e293b;border-radius:16px;padding:40px;border:1px solid #334155;">
<h1 style="margin:0 0 8px;font-size:24px;font-weight:700;color:#f8fafc;text-align:center;">Reset your password</h1>
<p style="margin:0 0 32px;font-size:14px;color:#94a3b8;text-align:center;">Click the button below to set a new password</p>
<p style="margin:0 0 32px;font-size:15px;color:#94a3b8;line-height:1.6;">We received a request to reset your password. Click the button below to choose a new password. If you didn't make this request, you can safely ignore this email.</p>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0">
<tr><td align="center" style="padding-bottom:32px;">
<a href="{reset_url}" style="display:inline-block;background:linear-gradient(135deg,#f59e0b 0%,#d97706 100%);color:white;text-decoration:none;padding:14px 32px;border-radius:10px;font-size:15px;font-weight:600;">Reset Password</a>
</td></tr></table>
<div style="height:1px;background:#334155;margin-bottom:24px;"></div>
<p style="margin:0 0 8px;font-size:12px;color:#64748b;text-align:center;">Or copy this link:</p>
<p style="margin:0 0 24px;font-size:12px;color:#f59e0b;text-align:center;word-break:break-all;background:#0f172a;padding:12px;border-radius:8px;">{reset_url}</p>
<p style="margin:0;font-size:12px;color:#64748b;text-align:center;">This link expires in <strong style="color:#94a3b8;">1 hour</strong></p>
</td></tr>
<tr><td align="center" style="padding-top:32px;"><p style="margin:0;font-size:12px;color:#475569;">Base &mdash; Business Management Platform</p></td></tr>
</table>
</td></tr></table>
</body></html>"#,
            reset_url = reset_url
        );

        self.send_email(to, "Reset your password - Base", &html)
            .await
    }

    /// Send a verification email.
    pub async fn send_verification(&self, to: &str, verify_token: &str) -> Result<(), String> {
        let verify_url = format!("{}/verify?token={}", self.frontend_url, verify_token);

        let html = format!(
            r#"<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>Verify Your Email</title></head>
<body style="margin:0;padding:0;background-color:#0f172a;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;">
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" style="min-height:100vh;">
<tr><td align="center" style="padding:40px 20px;">
<table role="presentation" width="100%" style="max-width:480px;" cellspacing="0" cellpadding="0">
<tr><td style="background:#1e293b;border-radius:16px;padding:40px;border:1px solid #334155;">
<h1 style="margin:0 0 16px;font-size:24px;font-weight:700;color:#f8fafc;text-align:center;">Verify your email</h1>
<p style="margin:0 0 32px;font-size:15px;color:#94a3b8;text-align:center;line-height:1.6;">Click the button below to verify your email address.</p>
<table role="presentation" width="100%"><tr><td align="center" style="padding-bottom:32px;">
<a href="{verify_url}" style="display:inline-block;background:linear-gradient(135deg,#6366f1 0%,#8b5cf6 100%);color:white;text-decoration:none;padding:14px 32px;border-radius:10px;font-size:15px;font-weight:600;">Verify Email</a>
</td></tr></table>
</td></tr>
</table></td></tr></table>
</body></html>"#,
            verify_url = verify_url
        );

        self.send_email(to, "Verify your email - Base", &html).await
    }
}
