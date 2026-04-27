use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Database model for an authenticated user.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct AuthUserModel {
    pub id: String, // ULID
    pub email: String,
    pub username: String,
    pub password_hash: String,
    pub first_name: String,
    pub last_name: String,
    pub role: String, // "user", "admin", "super_admin"
    pub is_active: bool,
    pub is_verified: bool,
    pub phone: Option<String>,
    pub is_phone_verified: bool,
    pub telegram_chat_id: Option<String>,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub backup_codes: sqlx::types::Json<Vec<String>>,
    pub google_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Database model for an active session.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct SessionModel {
    pub id: String, // ULID
    pub user_id: String,
    pub refresh_token_hash: String,
    pub user_agent: String,
    pub ip_address: String,
    pub device_info: Option<sqlx::types::Json<serde_json::Value>>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Database model for OTP records (phone/telegram verification).
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct OtpRecord {
    pub id: String, // ULID
    pub phone: Option<String>,
    pub code: String,
    pub purpose: String, // "register", "verify_phone"
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    /// For register flow: stores the pending user data.
    pub pending_user: Option<sqlx::types::Json<PendingUser>>,
}

/// Pending user data stored in an OTP record for phone registration.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PendingUser {
    pub phone: String,
    pub password_hash: String,
    pub first_name: String,
    pub last_name: String,
    pub telegram_chat_id: Option<String>,
}

/// Database model for audit log entries.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct AuditLog {
    pub id: String, // ULID
    pub user_id: String,
    pub action: String,
    pub ip_address: String,
    pub user_agent: String,
    pub details: Option<String>,
    pub created_at: DateTime<Utc>,
}
