use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{self, Utc};
use sha2::{Digest, Sha256};
use tonic::{Request, Response, Status};
use tracing::{info, warn};
use ulid::Ulid;

use crate::internal::interceptors::auth::{require_admin, require_auth};
use crate::internal::utils::cache_trait::CacheBackend;
use crate::internal::utils::email::EmailService;
use crate::internal::utils::error::AppError;
use crate::internal::utils::eventbus::EventBus;
use crate::internal::utils::google::GoogleAuth;
use crate::internal::utils::hibp;
use crate::internal::utils::jwt::JwtManager;
use crate::internal::utils::notifier::ResilientNotifier;
use crate::internal::utils::password;
use crate::internal::utils::sms::SmsService;
use crate::internal::utils::telegram::TelegramService;
use crate::internal::utils::validate::Validator;

use super::auth::{AuthUserModel, OtpRecord, PendingUser, SessionModel};
use super::auth_repo::AuthRepo;
use crate::internal::startup::proto::proto_auth::auth_service_server::AuthService;
use crate::internal::startup::proto::proto_auth::*;

/// Max login attempts before lockout.
const MAX_LOGIN_ATTEMPTS: u32 = 5;
/// Lockout window in seconds (15 minutes).
const LOCKOUT_WINDOW_SECS: u64 = 900;

pub struct AuthServiceImpl {
    pub(crate) repo: AuthRepo,
    jwt: Arc<JwtManager>,
    cache: Arc<dyn CacheBackend>,
    #[allow(dead_code)]
    email: Arc<EmailService>,
    #[allow(dead_code)]
    sms: Arc<SmsService>,
    telegram: Arc<TelegramService>,
    google: Arc<GoogleAuth>,
    notifier: Arc<ResilientNotifier>,
    event_bus: Arc<EventBus>,
    start_time: Instant,
}

impl AuthServiceImpl {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pool: &sqlx::PgPool,
        jwt: Arc<JwtManager>,
        cache: Arc<dyn CacheBackend>,
        email: Arc<EmailService>,
        sms: Arc<SmsService>,
        telegram: Arc<TelegramService>,
        google: Arc<GoogleAuth>,
        notifier: Arc<ResilientNotifier>,
        event_bus: Arc<EventBus>,
        start_time: Instant,
    ) -> Self {
        Self {
            repo: AuthRepo::new(pool),
            jwt,
            cache,
            email,
            sms,
            telegram,
            google,
            notifier,
            event_bus,
            start_time,
        }
    }
}

// ─── Helpers ─────────────────────────────────────────────────────

use crate::internal::utils::proto_convert::to_proto_ts;

fn user_to_profile(u: &AuthUserModel) -> UserProfile {
    UserProfile {
        id: u.id.clone(),
        email: u.email.clone(),
        username: u.username.clone(),
        first_name: u.first_name.clone(),
        last_name: u.last_name.clone(),
        role: u.role.clone(),
        is_active: u.is_active,
        is_verified: u.is_verified,
        created_at: to_proto_ts(u.created_at),
        updated_at: to_proto_ts(u.updated_at),
        totp_enabled: u.totp_enabled,
        phone: u.phone.clone().unwrap_or_default(),
        is_phone_verified: u.is_phone_verified,
    }
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

fn extract_user_agent<T>(req: &Request<T>) -> String {
    req.metadata()
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string()
}

fn extract_ip<T>(req: &Request<T>) -> String {
    req.remote_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn generate_otp() -> String {
    use rand::Rng;
    let code: u32 = rand::rng().random_range(0..1_000_000);
    format!("{:06}", code)
}

fn generate_reset_token() -> String {
    let bytes: [u8; 16] = rand::random();
    hex::encode(bytes)
}

// ─── Internal methods ────────────────────────────────────────────

impl AuthServiceImpl {
    async fn find_user_by_id(&self, id: &str) -> Result<AuthUserModel, AppError> {
        self.repo.find_user_by_id(id).await
    }

    fn create_tokens(&self, user_id: &str, role: &str) -> Result<(String, String, i64), AppError> {
        self.jwt
            .create_token_pair(user_id, role)
            .map_err(AppError::Internal)
    }

    async fn create_session(
        &self,
        user: &AuthUserModel,
        refresh_token: &str,
        user_agent: &str,
        ip: &str,
    ) {
        let session = SessionModel {
            id: Ulid::new().to_string(),
            user_id: user.id.clone(),
            refresh_token_hash: hash_token(refresh_token),
            user_agent: user_agent.to_string(),
            ip_address: ip.to_string(),
            device_info: None,
            created_at: Utc::now(),
            expires_at: Utc::now()
                + chrono::Duration::seconds(self.jwt.refresh_expiry_secs() as i64),
        };
        let _ = self.repo.insert_session(&session).await;
    }

    /// Record an audit event. Fire-and-forget (never blocks the RPC).
    async fn audit_event(
        &self,
        user_id: &str,
        action: &str,
        ip: &str,
        ua: &str,
        details: Option<String>,
    ) {
        self.repo
            .insert_audit(user_id, action, ip, ua, details)
            .await;
    }
}

// ─── gRPC Trait Implementation ───────────────────────────────────

#[tonic::async_trait]
impl AuthService for AuthServiceImpl {
    // ── Register ─────────────────────────────────────────────────

    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let req = request.into_inner();

        Validator::new()
            .required("email", &req.email)
            .email("email", &req.email)
            .required("username", &req.username)
            .min_len("username", &req.username, 3)
            .required("password", &req.password)
            .min_len("password", &req.password, 8)
            .max_len("password", &req.password, 128)
            .required("first_name", &req.first_name)
            .check()?;

        // Check password against known breaches (non-blocking)
        let (breached, breach_count) = hibp::check_password_breach(&req.password).await;
        if breached {
            warn!(count = breach_count, "Registration with breached password");
        }

        let existing = self
            .repo
            .find_user_by_email_or_username(&req.email, &req.username)
            .await?;

        if existing.is_some() {
            return Err(AppError::AlreadyExists("Email or username already taken".into()).into());
        }

        let now = Utc::now();
        let id = Ulid::new().to_string();
        let pw = req.password.clone();
        let password_hash = tokio::task::spawn_blocking(move || password::hash_password(&pw))
            .await
            .map_err(|e| AppError::Internal(format!("Hash task failed: {}", e)))?
            .map_err(AppError::Internal)?;

        let user = AuthUserModel {
            id: id.clone(),
            email: req.email.clone(),
            username: req.username,
            password_hash,
            first_name: req.first_name,
            last_name: req.last_name,
            role: "user".to_string(),
            is_active: true,
            is_verified: false,
            phone: None,
            is_phone_verified: false,
            telegram_chat_id: None,
            totp_secret: None,
            totp_enabled: false,
            backup_codes: sqlx::types::Json(Vec::new()),
            google_id: None,
            created_at: now,
            updated_at: now,
        };

        self.repo.insert_user(&user).await?;

        let (access, refresh, expires_in) = self.create_tokens(&id, "user")?;
        self.create_session(&user, &refresh, "register", "").await;

        // Send verification email via resilient notifier
        let verify_token = generate_reset_token();
        self.cache
            .set(
                &format!("verify_email:{}", verify_token),
                &id,
                Duration::from_secs(86400),
            )
            .await;
        let notifier = self.notifier.clone();
        let email_to = req.email.clone();
        let vt = verify_token.clone();
        tokio::spawn(async move {
            notifier.send_verification(&email_to, &vt).await;
        });

        self.audit_event(
            &id,
            "register",
            "",
            "",
            Some(format!("email={}", req.email)),
        )
        .await;

        // Emit event
        let bus = self.event_bus.clone();
        let event_email = req.email.clone();
        let event_id = id.clone();
        tokio::spawn(async move {
            bus.emit(
                crate::internal::utils::eventbus::EVENT_USER_REGISTERED,
                serde_json::json!({"user_id": event_id, "email": event_email}),
            )
            .await;
        });

        info!(user_id = %id, "User registered");

        Ok(Response::new(RegisterResponse {
            user: Some(user_to_profile(&user)),
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "Registration successful".to_string(),
        }))
    }

    // ── RegisterWithPhone ────────────────────────────────────────

    async fn register_with_phone(
        &self,
        request: Request<RegisterWithPhoneRequest>,
    ) -> Result<Response<RegisterWithPhoneResponse>, Status> {
        let req = request.into_inner();

        Validator::new()
            .required("phone", &req.phone)
            .required("password", &req.password)
            .min_len("password", &req.password, 8)
            .max_len("password", &req.password, 128)
            .check()?;

        // Rate limit: 1 OTP per phone per 60 seconds
        let throttle_key = format!("otp_throttle:{}", req.phone);
        if self.cache.exists(&throttle_key).await {
            return Err(AppError::FailedPrecondition(
                "Please wait before requesting another OTP".into(),
            )
            .into());
        }

        // Check if phone already exists
        let existing = self.repo.find_user_by_phone(&req.phone).await;

        if let Ok(Some(_)) = existing {
            return Err(AppError::AlreadyExists("Phone number already registered".into()).into());
        }

        let pw = req.password.clone();
        let password_hash = tokio::task::spawn_blocking(move || password::hash_password(&pw))
            .await
            .map_err(|e| AppError::Internal(format!("Hash task failed: {}", e)))?
            .map_err(AppError::Internal)?;

        let code = generate_otp();

        // Delete existing OTPs for this phone
        let _ = self.repo.delete_otps_by_phone(&req.phone, "register").await;

        let otp = OtpRecord {
            id: Ulid::new().to_string(),
            phone: Some(req.phone.clone()),
            code: hash_token(&code),
            purpose: "register".to_string(),
            expires_at: Utc::now() + chrono::Duration::minutes(5),
            created_at: Utc::now(),
            pending_user: Some(sqlx::types::Json(PendingUser {
                phone: req.phone.clone(),
                password_hash,
                first_name: req.first_name,
                last_name: req.last_name,
                telegram_chat_id: if req.telegram_chat_id.is_empty() {
                    None
                } else {
                    Some(req.telegram_chat_id)
                },
            })),
        };

        self.repo.insert_otp(&otp).await?;
        self.cache
            .set(&throttle_key, "1", Duration::from_secs(60))
            .await;

        // Send OTP via SMS (resilient)
        let notifier = self.notifier.clone();
        let phone = req.phone.clone();
        let otp_code = code.clone();
        tokio::spawn(async move {
            notifier.send_sms_otp(&phone, &otp_code).await;
        });

        info!(phone = %req.phone, "Phone register OTP created");

        Ok(Response::new(RegisterWithPhoneResponse {
            success: true,
            message: format!("OTP sent to {}", req.phone),
            phone: req.phone,
            expires_in: Some(prost_types::Duration {
                seconds: 300,
                nanos: 0,
            }),
        }))
    }

    // ── VerifyRegisterOTP ────────────────────────────────────────

    async fn verify_register_otp(
        &self,
        request: Request<VerifyRegisterOtpRequest>,
    ) -> Result<Response<VerifyRegisterOtpResponse>, Status> {
        let req = request.into_inner();

        let otp = self
            .repo
            .find_otp_by_phone_and_purpose(&req.phone, "register")
            .await
            .map_err(|_| AppError::InvalidArgument("Invalid or expired OTP".into()))?
            .ok_or(AppError::InvalidArgument("Invalid or expired OTP".into()))?;

        // Verify the submitted code matches the stored hash
        if hash_token(&req.code) != otp.code {
            return Err(AppError::InvalidArgument("Invalid OTP code".into()).into());
        }

        let pending = otp
            .pending_user
            .ok_or(AppError::Internal("Missing pending user data".into()))?
            .0; // unwrap Json<PendingUser> → PendingUser

        let now = Utc::now();
        let id = Ulid::new().to_string();

        let user = AuthUserModel {
            id: id.clone(),
            email: String::new(),
            username: pending.phone.clone(),
            password_hash: pending.password_hash,
            first_name: pending.first_name,
            last_name: pending.last_name,
            role: "user".to_string(),
            is_active: true,
            is_verified: true,
            phone: Some(pending.phone),
            is_phone_verified: true,
            telegram_chat_id: pending.telegram_chat_id,
            totp_secret: None,
            totp_enabled: false,
            backup_codes: sqlx::types::Json(Vec::new()),
            google_id: None,
            created_at: now,
            updated_at: now,
        };

        self.repo.insert_user(&user).await?;
        let _ = self.repo.delete_otp(&otp.id).await;

        let (access, refresh, expires_in) = self.create_tokens(&id, "user")?;
        self.create_session(&user, &refresh, "register-phone", "")
            .await;

        Ok(Response::new(VerifyRegisterOtpResponse {
            user: Some(user_to_profile(&user)),
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "Phone registration successful".to_string(),
        }))
    }

    // ── Login ────────────────────────────────────────────────────

    async fn login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let req = request.into_inner();

        // ── Account lockout check ────────────────────────────────
        let lockout_key = format!("lockout:{}", req.identifier);
        if let Some(count_str) = self.cache.get(&lockout_key).await {
            if count_str.parse::<u32>().unwrap_or(0) >= MAX_LOGIN_ATTEMPTS {
                warn!(identifier = %req.identifier, ip = %ip, "Login blocked: account locked");
                return Err(AppError::PermissionDenied(
                    "Account temporarily locked due to too many failed login attempts. Try again in 15 minutes.".into()
                ).into());
            }
        }

        let user = match self.repo.find_user_by_identifier(&req.identifier).await {
            Ok(Some(u)) => u,
            Ok(None) | Err(_) => {
                self.cache
                    .increment(&lockout_key, Duration::from_secs(LOCKOUT_WINDOW_SECS))
                    .await;
                return Err(AppError::Unauthenticated("Invalid credentials".into()).into());
            }
        };

        if !user.is_active {
            self.audit_event(
                &user.id,
                "login_blocked",
                &ip,
                &user_agent,
                Some("Account banned".into()),
            )
            .await;
            return Err(AppError::PermissionDenied("Account is banned".into()).into());
        }

        if user.password_hash.is_empty() {
            return Err(AppError::FailedPrecondition(
                "This account uses Google sign-in. Please use Google One Tap to log in.".into(),
            )
            .into());
        }

        let valid = password::verify_password(&req.password, &user.password_hash)
            .map_err(AppError::Internal)?;

        if !valid {
            let attempts = self
                .cache
                .increment(&lockout_key, Duration::from_secs(LOCKOUT_WINDOW_SECS))
                .await;
            warn!(user_id = %user.id, ip = %ip, attempts, "Failed login attempt");
            self.audit_event(
                &user.id,
                "login_failed",
                &ip,
                &user_agent,
                Some(format!("Attempt {}/{}", attempts, MAX_LOGIN_ATTEMPTS)),
            )
            .await;
            return Err(AppError::Unauthenticated("Invalid credentials".into()).into());
        }

        // Successful login — reset lockout counter
        self.cache.delete(&lockout_key).await;

        if user.totp_enabled {
            return Ok(Response::new(LoginResponse {
                user: Some(user_to_profile(&user)),
                tokens: None,
                message: "2FA verification required".to_string(),
            }));
        }

        let (access, refresh, expires_in) = self.create_tokens(&user.id, &user.role)?;
        self.create_session(&user, &refresh, &user_agent, &ip).await;
        self.audit_event(&user.id, "login", &ip, &user_agent, None)
            .await;

        // Emit event
        let bus = self.event_bus.clone();
        let event_id = user.id.clone();
        tokio::spawn(async move {
            bus.emit(
                crate::internal::utils::eventbus::EVENT_USER_LOGIN,
                serde_json::json!({"user_id": event_id}),
            )
            .await;
        });

        // GeoIP enrichment (non-blocking, fails open)
        let geo = crate::internal::utils::geoip::lookup(&ip).await;
        let geo_info = geo
            .as_ref()
            .map(|g| format!("{}, {} ({})", g.city, g.country, g.isp))
            .unwrap_or_default();

        info!(user_id = %user.id, ip = %ip, geo = %geo_info, "User logged in");

        Ok(Response::new(LoginResponse {
            user: Some(user_to_profile(&user)),
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "Login successful".to_string(),
        }))
    }

    // ── Logout ───────────────────────────────────────────────────

    async fn logout(
        &self,
        request: Request<LogoutRequest>,
    ) -> Result<Response<LogoutResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let user_id = require_auth(&request)
            .ok()
            .map(|(id, _)| id)
            .unwrap_or_default();

        // Blacklist the access token from the Authorization header
        if let Some(auth_val) = request.metadata().get("authorization") {
            if let Ok(val) = auth_val.to_str() {
                let token = val.strip_prefix("Bearer ").unwrap_or(val);
                let blacklist_key = format!("blacklist:{}", hash_token(token));
                self.cache
                    .set(
                        &blacklist_key,
                        "1",
                        Duration::from_secs(self.jwt.access_expiry_secs()),
                    )
                    .await;
            }
        }

        let req = request.into_inner();
        let token_hash = hash_token(&req.refresh_token);
        self.repo.delete_sessions_by_token_hash(&token_hash).await?;

        if !user_id.is_empty() {
            self.audit_event(&user_id, "logout", &ip, &user_agent, None)
                .await;

            // Emit event
            let bus = self.event_bus.clone();
            let event_id = user_id.clone();
            tokio::spawn(async move {
                bus.emit(
                    crate::internal::utils::eventbus::EVENT_USER_LOGOUT,
                    serde_json::json!({"user_id": event_id}),
                )
                .await;
            });
        }

        Ok(Response::new(LogoutResponse {
            success: true,
            message: "Logged out successfully".to_string(),
        }))
    }

    // ── Refresh Token ────────────────────────────────────────────

    async fn refresh_token(
        &self,
        request: Request<RefreshTokenRequest>,
    ) -> Result<Response<RefreshTokenResponse>, Status> {
        let req = request.into_inner();

        let claims = self
            .jwt
            .validate_refresh_token(&req.refresh_token)
            .map_err(AppError::Unauthenticated)?;

        let old_hash = hash_token(&req.refresh_token);

        // Use repo methods for session operations
        let session = match self.repo.find_session_by_token_hash(&old_hash).await? {
            Some(s) => s,
            None => {
                // Refresh token reuse detected — the token was already rotated.
                // Revoke all sessions for this user as a precaution.
                warn!(user_id = %claims.sub, "Refresh token reuse detected, revoking all sessions");
                let _ = self.repo.delete_all_sessions(&claims.sub).await;
                return Err(AppError::Unauthenticated(
                    "Session not found or revoked. All sessions have been terminated for security."
                        .into(),
                )
                .into());
            }
        };

        let (access, refresh, expires_in) = self.create_tokens(&claims.sub, &claims.role)?;

        self.repo
            .update_session_token(&session.id, &hash_token(&refresh))
            .await?;

        Ok(Response::new(RefreshTokenResponse {
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "Token refreshed".to_string(),
        }))
    }

    // ── Get Profile ──────────────────────────────────────────────

    async fn get_profile(
        &self,
        request: Request<GetProfileRequest>,
    ) -> Result<Response<GetProfileResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let user = self.find_user_by_id(&user_id).await?;
        Ok(Response::new(GetProfileResponse {
            user: Some(user_to_profile(&user)),
        }))
    }

    // ── Update Profile ───────────────────────────────────────────

    async fn update_profile(
        &self,
        request: Request<UpdateProfileRequest>,
    ) -> Result<Response<UpdateProfileResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        // Use parameterized queries to prevent SQL injection
        let mut fields: Vec<(&str, Box<dyn super::auth_repo::SqlParam>)> = Vec::new();
        if !req.first_name.is_empty() {
            fields.push(("first_name", Box::new(req.first_name.clone())));
        }
        if !req.last_name.is_empty() {
            fields.push(("last_name", Box::new(req.last_name.clone())));
        }

        if fields.is_empty() {
            let user = self.repo.find_user_by_id(&user_id).await?;
            return Ok(Response::new(UpdateProfileResponse {
                user: Some(user_to_profile(&user)),
                message: "No changes".to_string(),
            }));
        }

        self.repo.update_user(&user_id, fields).await?;
        let user = self.repo.find_user_by_id(&user_id).await?;

        Ok(Response::new(UpdateProfileResponse {
            user: Some(user_to_profile(&user)),
            message: "Profile updated".to_string(),
        }))
    }

    // ── Change Password ──────────────────────────────────────────

    async fn change_password(
        &self,
        request: Request<ChangePasswordRequest>,
    ) -> Result<Response<ChangePasswordResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        Validator::new()
            .required("new_password", &req.new_password)
            .min_len("new_password", &req.new_password, 8)
            .max_len("new_password", &req.new_password, 128)
            .check()?;

        // Check new password against known breaches
        let (breached, breach_count) = hibp::check_password_breach(&req.new_password).await;
        if breached {
            warn!(
                count = breach_count,
                "Password change with breached password"
            );
        }

        let user = self.find_user_by_id(&user_id).await?;

        if user.password_hash.is_empty() {
            return Err(AppError::FailedPrecondition(
                "Cannot change password for accounts without a password (e.g. Google sign-in)"
                    .into(),
            )
            .into());
        }

        let valid = password::verify_password(&req.current_password, &user.password_hash)
            .map_err(AppError::Internal)?;

        if !valid {
            return Err(AppError::Unauthenticated("Current password is incorrect".into()).into());
        }

        let pw = req.new_password.clone();
        let new_hash = tokio::task::spawn_blocking(move || password::hash_password(&pw))
            .await
            .map_err(|e| AppError::Internal(format!("Hash task failed: {}", e)))?
            .map_err(AppError::Internal)?;

        self.repo.set_password_hash(&user_id, &new_hash).await?;

        // Invalidate all existing sessions and blacklist tokens issued before now
        let now_ts = Utc::now().timestamp().to_string();
        self.cache
            .set(
                &format!("blacklist_user:{}", user_id),
                &now_ts,
                Duration::from_secs(self.jwt.access_expiry_secs()),
            )
            .await;
        let _ = self.repo.delete_all_sessions(&user_id).await;

        self.audit_event(&user_id, "password_change", &ip, &user_agent, None)
            .await;

        // Emit event
        let bus = self.event_bus.clone();
        let event_id = user_id.clone();
        tokio::spawn(async move {
            bus.emit(
                crate::internal::utils::eventbus::EVENT_PASSWORD_CHANGED,
                serde_json::json!({"user_id": event_id}),
            )
            .await;
        });

        Ok(Response::new(ChangePasswordResponse {
            success: true,
            message: "Password changed successfully. Please sign in again.".to_string(),
        }))
    }

    // ── Delete Account ───────────────────────────────────────────

    async fn delete_account(
        &self,
        request: Request<DeleteAccountRequest>,
    ) -> Result<Response<DeleteAccountResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let user = self.find_user_by_id(&user_id).await?;

        if user.password_hash.is_empty() {
            return Err(AppError::FailedPrecondition(
                "Cannot delete account without a password. Use a different method.".into(),
            )
            .into());
        }

        let valid = password::verify_password(&req.password, &user.password_hash)
            .map_err(AppError::Internal)?;

        if !valid {
            return Err(AppError::Unauthenticated("Password is incorrect".into()).into());
        }

        self.repo.delete_user(&user_id).await?;
        let _ = self.repo.delete_all_sessions(&user_id).await;

        self.audit_event(&user_id, "account_delete", &ip, &user_agent, None)
            .await;

        // Emit event
        let bus = self.event_bus.clone();
        let event_id = user_id.clone();
        tokio::spawn(async move {
            bus.emit(
                crate::internal::utils::eventbus::EVENT_USER_DELETED,
                serde_json::json!({"user_id": event_id}),
            )
            .await;
        });

        info!(user_id = %user_id, "Account deleted");

        Ok(Response::new(DeleteAccountResponse {
            success: true,
            message: "Account deleted".to_string(),
        }))
    }

    // ── List Sessions ────────────────────────────────────────────

    async fn list_sessions(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        let caller_ua = extract_user_agent(&request);
        let caller_ip = extract_ip(&request);
        let (user_id, _) = require_auth(&request)?;

        let models = self.repo.list_sessions(&user_id).await?;

        let total = models.len() as i32;
        let sessions = models
            .iter()
            .map(|s| Session {
                id: s.id.clone(),
                user_agent: s.user_agent.clone(),
                ip_address: s.ip_address.clone(),
                created_at: to_proto_ts(s.created_at),
                expires_at: to_proto_ts(s.expires_at),
                is_current: s.user_agent == caller_ua && s.ip_address == caller_ip,
                device_info: None,
            })
            .collect();

        Ok(Response::new(ListSessionsResponse {
            sessions,
            total_count: total,
        }))
    }

    // ── Revoke Session ───────────────────────────────────────────

    async fn revoke_session(
        &self,
        request: Request<RevokeSessionRequest>,
    ) -> Result<Response<RevokeSessionResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let result = self.repo.delete_session(&req.session_id, &user_id).await?;

        if result == 0 {
            return Err(AppError::NotFound("Session not found".into()).into());
        }

        Ok(Response::new(RevokeSessionResponse {
            success: true,
            message: "Session revoked".to_string(),
        }))
    }

    // ── Revoke All Sessions ──────────────────────────────────────

    async fn revoke_all_sessions(
        &self,
        request: Request<RevokeAllSessionsRequest>,
    ) -> Result<Response<RevokeAllSessionsResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let revoked_count = if !req.current_refresh_token.is_empty() {
            let current_hash = hash_token(&req.current_refresh_token);
            self.repo
                .delete_sessions_except(&user_id, &current_hash)
                .await?
        } else {
            self.repo.delete_all_sessions(&user_id).await?
        };

        Ok(Response::new(RevokeAllSessionsResponse {
            success: true,
            revoked_count: revoked_count as i32,
            message: format!("{} sessions revoked", revoked_count),
        }))
    }

    // ── Verify Email ─────────────────────────────────────────────

    async fn verify_email(
        &self,
        request: Request<VerifyEmailRequest>,
    ) -> Result<Response<VerifyEmailResponse>, Status> {
        let req = request.into_inner();

        if req.token.is_empty() {
            return Err(AppError::InvalidArgument("Invalid verification token".into()).into());
        }

        // Look up the real user ID from the cached token
        let cache_key = format!("verify_email:{}", req.token);
        let user_id = self
            .cache
            .get(&cache_key)
            .await
            .ok_or(AppError::InvalidArgument(
                "Verification token is invalid or expired".into(),
            ))?;

        let result = self.repo.set_verified(&user_id, true).await?;

        if result == 0 {
            return Err(AppError::NotFound("User not found".into()).into());
        }

        self.cache.delete(&cache_key).await;

        Ok(Response::new(VerifyEmailResponse {
            success: true,
            message: "Email verified".to_string(),
        }))
    }

    // ── Resend Verification ──────────────────────────────────────

    async fn resend_verification(
        &self,
        request: Request<ResendVerificationRequest>,
    ) -> Result<Response<ResendVerificationResponse>, Status> {
        let req = request.into_inner();

        // Rate limit: 3 resends per email per 60 seconds
        let throttle_key = format!("resend_throttle:{}", req.email);
        if let Some(count_str) = self.cache.get(&throttle_key).await {
            if count_str.parse::<u32>().unwrap_or(0) >= 3 {
                return Err(AppError::FailedPrecondition(
                    "Too many requests. Please wait before requesting another verification email."
                        .into(),
                )
                .into());
            }
        }

        let user = self
            .repo
            .find_user_by_email(&req.email)
            .await?
            .ok_or(AppError::NotFound("User not found".into()))?;

        if user.is_verified {
            return Err(AppError::FailedPrecondition("Already verified".into()).into());
        }

        // Send verification email with random token
        let verify_token = generate_reset_token();
        self.cache
            .set(
                &format!("verify_email:{}", verify_token),
                &user.id,
                Duration::from_secs(86400),
            )
            .await;
        let notifier = self.notifier.clone();
        let email_to = user.email.clone();
        let vt = verify_token.clone();
        tokio::spawn(async move {
            notifier.send_verification(&email_to, &vt).await;
        });

        self.cache
            .increment(&throttle_key, Duration::from_secs(60))
            .await;
        info!(email = %req.email, "Verification email resent");

        Ok(Response::new(ResendVerificationResponse {
            success: true,
            message: "Verification email sent".to_string(),
        }))
    }

    // ── Forgot Password ──────────────────────────────────────────

    async fn forgot_password(
        &self,
        request: Request<ForgotPasswordRequest>,
    ) -> Result<Response<ForgotPasswordResponse>, Status> {
        let req = request.into_inner();

        // Rate limit: 3 resets per email per 60 seconds
        let throttle_key = format!("reset_throttle:{}", req.email);
        if let Some(count_str) = self.cache.get(&throttle_key).await {
            if count_str.parse::<u32>().unwrap_or(0) >= 3 {
                // Still return success to avoid leaking whether email exists
                return Ok(Response::new(ForgotPasswordResponse {
                    success: true,
                    message: "If the email exists, a reset link has been sent".to_string(),
                }));
            }
        }
        self.cache
            .increment(&throttle_key, Duration::from_secs(60))
            .await;

        // Don't reveal whether email exists
        if let Ok(Some(user)) = self.repo.find_user_by_email(&req.email).await {
            let token = generate_reset_token();

            // Store token → user_id in cache with 1 hour TTL
            self.cache
                .set(
                    &format!("reset:{}", token),
                    &user.id,
                    Duration::from_secs(3600),
                )
                .await;

            // Send reset email (resilient)
            let notifier = self.notifier.clone();
            let email_to = user.email.clone();
            let reset_token = token.clone();
            tokio::spawn(async move {
                notifier.send_password_reset(&email_to, &reset_token).await;
            });

            // Emit event
            let bus = self.event_bus.clone();
            let event_id = user.id.clone();
            tokio::spawn(async move {
                bus.emit(
                    crate::internal::utils::eventbus::EVENT_PASSWORD_RESET,
                    serde_json::json!({"user_id": event_id}),
                )
                .await;
            });

            info!(email = %req.email, "Password reset token generated");
        }

        Ok(Response::new(ForgotPasswordResponse {
            success: true,
            message: "If the email exists, a reset link has been sent".to_string(),
        }))
    }

    // ── Reset Password ───────────────────────────────────────────

    async fn reset_password(
        &self,
        request: Request<ResetPasswordRequest>,
    ) -> Result<Response<ResetPasswordResponse>, Status> {
        let req = request.into_inner();

        Validator::new()
            .required("token", &req.token)
            .required("new_password", &req.new_password)
            .min_len("new_password", &req.new_password, 8)
            .max_len("new_password", &req.new_password, 128)
            .check()?;

        // Check new password against known breaches
        let (breached, breach_count) = hibp::check_password_breach(&req.new_password).await;
        if breached {
            warn!(
                count = breach_count,
                "Password reset with breached password"
            );
        }

        let cache_key = format!("reset:{}", req.token);
        let user_id = self
            .cache
            .get(&cache_key)
            .await
            .ok_or(AppError::InvalidArgument(
                "Reset token is invalid or expired".into(),
            ))?;

        let pw = req.new_password.clone();
        let new_hash = tokio::task::spawn_blocking(move || password::hash_password(&pw))
            .await
            .map_err(|e| AppError::Internal(format!("Hash task failed: {}", e)))?
            .map_err(AppError::Internal)?;

        self.repo.set_password_hash(&user_id, &new_hash).await?;

        // Invalidate token, blacklist user's access tokens, and kill all sessions
        self.cache.delete(&cache_key).await;
        let now_ts = Utc::now().timestamp().to_string();
        self.cache
            .set(
                &format!("blacklist_user:{}", user_id),
                &now_ts,
                Duration::from_secs(self.jwt.access_expiry_secs()),
            )
            .await;
        let _ = self.repo.delete_all_sessions(&user_id).await;

        self.audit_event(&user_id, "password_reset", "", "", None)
            .await;
        info!(user_id = %user_id, "Password reset completed");

        Ok(Response::new(ResetPasswordResponse {
            success: true,
            message: "Password reset successful".to_string(),
        }))
    }

    // ── 2FA: Setup ───────────────────────────────────────────────

    async fn setup2_fa(
        &self,
        request: Request<Setup2FaRequest>,
    ) -> Result<Response<Setup2FaResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;

        let secret = totp_rs::Secret::generate_secret();
        let secret_base32 = secret.to_encoded().to_string();

        let backup_codes: Vec<String> = (0..10).map(|_| generate_otp()).collect();
        let backup_hashes: Vec<String> = backup_codes.iter().map(|c| hash_token(c)).collect();

        let backup_json = serde_json::to_value(&backup_hashes).unwrap_or_default();
        self.repo
            .set_totp(&user_id, Some(&secret_base32), false, &backup_json)
            .await?;

        let user = self.find_user_by_id(&user_id).await?;

        let totp = totp_rs::TOTP::new(
            totp_rs::Algorithm::SHA1,
            6,
            1,
            30,
            secret
                .to_bytes()
                .map_err(|e| AppError::Internal(format!("Secret error: {}", e)))?,
            Some("Base".to_string()),
            user.email.clone(),
        )
        .map_err(|e| AppError::Internal(format!("TOTP error: {}", e)))?;

        let qr_url = totp.get_url();

        Ok(Response::new(Setup2FaResponse {
            secret: secret_base32,
            qr_code_url: qr_url,
            backup_codes,
        }))
    }

    // ── 2FA: Enable ──────────────────────────────────────────────

    async fn enable2_fa(
        &self,
        request: Request<Enable2FaRequest>,
    ) -> Result<Response<Enable2FaResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let user = self.find_user_by_id(&user_id).await?;

        let secret_str = user
            .totp_secret
            .as_ref()
            .ok_or(AppError::FailedPrecondition(
                "2FA not set up. Call Setup2FA first.".into(),
            ))?;

        let secret = totp_rs::Secret::Encoded(secret_str.clone());
        let totp = totp_rs::TOTP::new(
            totp_rs::Algorithm::SHA1,
            6,
            1,
            30,
            secret
                .to_bytes()
                .map_err(|e| AppError::Internal(format!("Secret error: {}", e)))?,
            Some("Base".to_string()),
            user.email.clone(),
        )
        .map_err(|e| AppError::Internal(format!("TOTP error: {}", e)))?;

        let valid = totp
            .check_current(&req.code)
            .map_err(|e| AppError::Internal(format!("TOTP check error: {}", e)))?;

        if !valid {
            return Err(AppError::InvalidArgument("Invalid 2FA code".into()).into());
        }

        self.repo.set_totp_enabled(&user_id, true).await?;

        self.audit_event(&user_id, "2fa_enable", "", "", None).await;

        Ok(Response::new(Enable2FaResponse {
            success: true,
            message: "2FA enabled".to_string(),
        }))
    }

    // ── 2FA: Disable ─────────────────────────────────────────────

    async fn disable2_fa(
        &self,
        request: Request<Disable2FaRequest>,
    ) -> Result<Response<Disable2FaResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let user = self.find_user_by_id(&user_id).await?;

        if user.password_hash.is_empty() {
            return Err(AppError::FailedPrecondition(
                "Cannot disable 2FA for accounts without a password".into(),
            )
            .into());
        }

        let valid = password::verify_password(&req.password, &user.password_hash)
            .map_err(AppError::Internal)?;

        if !valid {
            return Err(AppError::Unauthenticated("Password is incorrect".into()).into());
        }

        self.repo
            .set_totp(&user_id, None, false, &serde_json::json!([]))
            .await?;

        self.audit_event(&user_id, "2fa_disable", "", "", None)
            .await;

        Ok(Response::new(Disable2FaResponse {
            success: true,
            message: "2FA disabled".to_string(),
        }))
    }

    // ── 2FA: Verify (complete login) ─────────────────────────────

    async fn verify2_fa(
        &self,
        request: Request<Verify2FaRequest>,
    ) -> Result<Response<Verify2FaResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let req = request.into_inner();

        // Rate limit 2FA attempts (5 per 15 min per user)
        let tfa_lockout_key = format!("tfa_lockout:{}", req.user_id);
        if let Some(count_str) = self.cache.get(&tfa_lockout_key).await {
            if count_str.parse::<u32>().unwrap_or(0) >= 5 {
                return Err(AppError::PermissionDenied(
                    "Too many 2FA attempts. Please try again later.".into(),
                )
                .into());
            }
        }

        let user = self.find_user_by_id(&req.user_id).await?;

        let secret_str = user
            .totp_secret
            .as_ref()
            .ok_or(AppError::FailedPrecondition("2FA not configured".into()))?;

        let secret = totp_rs::Secret::Encoded(secret_str.clone());
        let totp = totp_rs::TOTP::new(
            totp_rs::Algorithm::SHA1,
            6,
            1,
            30,
            secret
                .to_bytes()
                .map_err(|e| AppError::Internal(format!("Secret error: {}", e)))?,
            Some("Base".to_string()),
            user.email.clone(),
        )
        .map_err(|e| AppError::Internal(format!("TOTP error: {}", e)))?;

        let mut valid = totp
            .check_current(&req.code)
            .map_err(|e| AppError::Internal(format!("TOTP check error: {}", e)))?;

        if !valid {
            let code_hash = hash_token(&req.code);
            if user.backup_codes.contains(&code_hash) {
                valid = true;
                let remaining: Vec<&String> = user
                    .backup_codes
                    .iter()
                    .filter(|c| **c != code_hash)
                    .collect();
                let remaining_json = serde_json::to_value(&remaining).unwrap_or_default();
                self.repo
                    .set_backup_codes(&req.user_id, &remaining_json)
                    .await?;
            }
        }

        if !valid {
            self.cache
                .increment(&tfa_lockout_key, Duration::from_secs(LOCKOUT_WINDOW_SECS))
                .await;
            self.audit_event(&req.user_id, "2fa_failed", &ip, &user_agent, None)
                .await;
            return Err(AppError::Unauthenticated("Invalid 2FA code".into()).into());
        }

        // Success — clear lockout
        self.cache.delete(&tfa_lockout_key).await;

        let (access, refresh, expires_in) = self.create_tokens(&user.id, &user.role)?;
        self.create_session(&user, &refresh, &user_agent, &ip).await;
        self.audit_event(&user.id, "login_2fa", &ip, &user_agent, None)
            .await;

        Ok(Response::new(Verify2FaResponse {
            user: Some(user_to_profile(&user)),
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "2FA verified".to_string(),
        }))
    }

    // ── Send Phone OTP ───────────────────────────────────────────

    async fn send_phone_otp(
        &self,
        request: Request<SendPhoneOtpRequest>,
    ) -> Result<Response<SendPhoneOtpResponse>, Status> {
        let req = request.into_inner();

        // Rate limit: 1 OTP per phone per 60 seconds
        let throttle_key = format!("otp_throttle:{}", req.phone);
        if self.cache.exists(&throttle_key).await {
            return Err(AppError::FailedPrecondition(
                "Please wait before requesting another OTP".into(),
            )
            .into());
        }

        let code = generate_otp();

        // Delete existing OTPs
        let _ = self
            .repo
            .delete_otps_by_phone(&req.phone, "verify_phone")
            .await;

        let otp = OtpRecord {
            id: Ulid::new().to_string(),
            phone: Some(req.phone.clone()),
            code: hash_token(&code),
            purpose: "verify_phone".to_string(),
            expires_at: Utc::now() + chrono::Duration::minutes(5),
            created_at: Utc::now(),
            pending_user: None,
        };

        self.repo.insert_otp(&otp).await?;
        self.cache
            .set(&throttle_key, "1", Duration::from_secs(60))
            .await;

        // Send via SMS (resilient)
        let notifier = self.notifier.clone();
        let phone = req.phone.clone();
        let otp_code = code.clone();
        tokio::spawn(async move {
            notifier.send_sms_otp(&phone, &otp_code).await;
        });

        info!(phone = %req.phone, "Phone OTP sent");

        Ok(Response::new(SendPhoneOtpResponse {
            success: true,
            message: "OTP sent".to_string(),
            phone: req.phone,
            expires_in: Some(prost_types::Duration {
                seconds: 300,
                nanos: 0,
            }),
        }))
    }

    // ── Verify Phone OTP ─────────────────────────────────────────

    async fn verify_phone_otp(
        &self,
        request: Request<VerifyPhoneOtpRequest>,
    ) -> Result<Response<VerifyPhoneOtpResponse>, Status> {
        let auth_info = require_auth(&request).ok();
        let user_id = auth_info.map(|(id, _)| id).unwrap_or_default();
        let req = request.into_inner();

        let otp = self
            .repo
            .find_otp_by_phone_and_purpose(&req.phone, "verify_phone")
            .await
            .map_err(|_| AppError::InvalidArgument("Invalid or expired OTP".into()))?
            .ok_or(AppError::InvalidArgument("Invalid or expired OTP".into()))?;

        // Verify the submitted code matches the stored hash
        if hash_token(&req.code) != otp.code {
            return Err(AppError::InvalidArgument("Invalid OTP code".into()).into());
        }

        let _ = self.repo.delete_otp(&otp.id).await;

        // If authenticated, update user's phone
        if !user_id.is_empty() {
            let _ = self
                .repo
                .set_phone_verified(&user_id, &req.phone, true)
                .await;
        }

        Ok(Response::new(VerifyPhoneOtpResponse {
            success: true,
            message: "Phone verified".to_string(),
            is_phone_verified: true,
        }))
    }

    // ── Link Telegram ────────────────────────────────────────────

    async fn link_telegram(
        &self,
        request: Request<LinkTelegramRequest>,
    ) -> Result<Response<LinkTelegramResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        self.repo
            .set_telegram_chat_id(&user_id, Some(&req.chat_id))
            .await?;

        Ok(Response::new(LinkTelegramResponse {
            success: true,
            message: "Telegram linked".to_string(),
        }))
    }

    // ── Unlink Telegram ──────────────────────────────────────────

    async fn unlink_telegram(
        &self,
        request: Request<UnlinkTelegramRequest>,
    ) -> Result<Response<UnlinkTelegramResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;

        self.repo
            .set_telegram_chat_id(&user_id, None)
            .await?;

        Ok(Response::new(UnlinkTelegramResponse {
            success: true,
            message: "Telegram unlinked".to_string(),
        }))
    }

    // ── Send Telegram OTP ────────────────────────────────────────

    async fn send_telegram_otp(
        &self,
        request: Request<SendTelegramOtpRequest>,
    ) -> Result<Response<SendTelegramOtpResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;

        // Rate limit: 1 OTP per user per 60 seconds
        let throttle_key = format!("otp_throttle:tg:{}", user_id);
        if self.cache.exists(&throttle_key).await {
            return Err(AppError::FailedPrecondition(
                "Please wait before requesting another OTP".into(),
            )
            .into());
        }

        let user = self.find_user_by_id(&user_id).await?;

        let code = generate_otp();

        // Store in cache with 5min TTL
        self.cache
            .set(
                &format!("telegram_otp:{}", user_id),
                &code,
                Duration::from_secs(300),
            )
            .await;

        self.cache
            .set(&throttle_key, "1", Duration::from_secs(60))
            .await;

        // Send via phone (resilient notifier) or chat_id (Bot API direct)
        if let Some(ref phone) = user.phone {
            let notifier = self.notifier.clone();
            let phone_clone = phone.clone();
            let code_clone = code.clone();
            tokio::spawn(async move {
                notifier.send_telegram_otp(&phone_clone, &code_clone).await;
            });
        } else if let Some(ref chat_id) = user.telegram_chat_id {
            let tg = self.telegram.clone();
            let chat_id_clone = chat_id.clone();
            let code_clone = code.clone();
            tokio::spawn(async move {
                let _ = tg.send_otp_via_bot(&chat_id_clone, &code_clone).await;
            });
        } else {
            return Err(AppError::FailedPrecondition(
                "No phone number or Telegram chat linked".into(),
            )
            .into());
        }

        info!(user_id = %user_id, "Telegram OTP sent");

        Ok(Response::new(SendTelegramOtpResponse {
            success: true,
            message: "OTP sent to Telegram".to_string(),
            expires_in: Some(prost_types::Duration {
                seconds: 300,
                nanos: 0,
            }),
        }))
    }

    // ── Verify Telegram OTP ──────────────────────────────────────

    async fn verify_telegram_otp(
        &self,
        request: Request<VerifyTelegramOtpRequest>,
    ) -> Result<Response<VerifyTelegramOtpResponse>, Status> {
        let (user_id, _) = require_auth(&request)?;
        let req = request.into_inner();

        let cache_key = format!("telegram_otp:{}", user_id);
        let cached = self
            .cache
            .get(&cache_key)
            .await
            .ok_or(AppError::InvalidArgument("Invalid or expired OTP".into()))?;

        if cached != req.code {
            return Err(AppError::InvalidArgument("Invalid OTP code".into()).into());
        }

        self.cache.delete(&cache_key).await;

        Ok(Response::new(VerifyTelegramOtpResponse {
            success: true,
            message: "Telegram verified".to_string(),
        }))
    }

    // ── Get Wallet Balance ───────────────────────────────────────

    async fn get_wallet_balance(
        &self,
        request: Request<GetWalletBalanceRequest>,
    ) -> Result<Response<GetWalletBalanceResponse>, Status> {
        let (_, _) = require_auth(&request)?;

        // Placeholder: return empty wallets
        Ok(Response::new(GetWalletBalanceResponse {
            wallets: vec![WalletAccount {
                currency: "USD".to_string(),
                balance: 0.0,
                pending: 0.0,
            }],
        }))
    }

    // ── Google One Tap ───────────────────────────────────────────

    async fn google_one_tap(
        &self,
        request: Request<GoogleOneTapRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let req = request.into_inner();

        let token_info = self
            .google
            .verify_id_token(&req.credential)
            .await
            .map_err(AppError::Unauthenticated)?;

        let google_id = token_info
            .sub
            .ok_or(AppError::InvalidArgument("Missing Google user ID".into()))?;

        // Verify the email is verified by Google
        if token_info.email_verified.as_deref() != Some("true") {
            return Err(AppError::FailedPrecondition("Google email is not verified".into()).into());
        }

        // Try to find existing user by Google ID
        let user = match self.repo.find_user_by_google_id(&google_id).await {
            Ok(Some(u)) => u,
            _ => {
                // Also check by email
                let email = token_info.email.unwrap_or_default();
                match self.repo.find_user_by_email(&email).await {
                    Ok(Some(mut existing)) => {
                        // Link Google ID to existing account
                        self.repo
                            .set_google_id_verified(&existing.id, &google_id)
                            .await?;
                        existing.google_id = Some(google_id.clone());
                        existing.is_verified = true;
                        existing
                    }
                    _ => {
                        // Create new user
                        let now = Utc::now();
                        let id = Ulid::new().to_string();
                        let username = format!("google_{}", &google_id[..google_id.len().min(8)]);

                        let new_user = AuthUserModel {
                            id: id.clone(),
                            email,
                            username,
                            password_hash: String::new(),
                            first_name: token_info.given_name.unwrap_or_default(),
                            last_name: token_info.family_name.unwrap_or_default(),
                            role: "user".to_string(),
                            is_active: true,
                            is_verified: true,
                            phone: None,
                            is_phone_verified: false,
                            telegram_chat_id: None,
                            totp_secret: None,
                            totp_enabled: false,
                            backup_codes: sqlx::types::Json(Vec::new()),
                            google_id: Some(google_id),
                            created_at: now,
                            updated_at: now,
                        };

                        self.repo.insert_user(&new_user).await?;
                        new_user
                    }
                }
            }
        };

        let (access, refresh, expires_in) = self.create_tokens(&user.id, &user.role)?;
        self.create_session(&user, &refresh, &user_agent, &ip).await;

        Ok(Response::new(LoginResponse {
            user: Some(user_to_profile(&user)),
            tokens: Some(TokenPair {
                access_token: access,
                refresh_token: refresh,
                expires_in,
            }),
            message: "Google login successful".to_string(),
        }))
    }

    // ── Admin: List Users (cursor pagination) ────────────────────

    async fn list_users(
        &self,
        request: Request<ListUsersRequest>,
    ) -> Result<Response<ListUsersResponse>, Status> {
        require_admin(&request)?;
        let req = request.into_inner();

        let pag = crate::internal::utils::pagination::CursorPagination::from_proto(
            &req.cursor,
            req.page_size,
        );

        // Build base filter
        let _search = if req.search.is_empty() {
            None
        } else {
            Some(req.search.as_str())
        };

        let total = self.repo.count_users_active().await?;

        let limit = pag.limit;
        let users_list = self.repo.find_users(limit).await?;

        let has_more = users_list.len() > limit as usize;
        let mut models = users_list;
        if has_more {
            models.pop(); // remove the extra one
        }

        let next_cursor = models.last().map(|u| u.id.clone()).unwrap_or_default();
        let users = models.iter().map(user_to_profile).collect();

        Ok(Response::new(ListUsersResponse {
            users,
            total_count: total,
            next_cursor,
            has_more,
        }))
    }

    // ── Admin: Ban User ──────────────────────────────────────────

    async fn ban_user(
        &self,
        request: Request<BanUserRequest>,
    ) -> Result<Response<BanUserResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let (admin_id, _) = require_admin(&request)?;
        let req = request.into_inner();

        if req.user_id == admin_id {
            return Err(AppError::InvalidArgument("Cannot ban/unban yourself".into()).into());
        }

        let result = self.repo.set_active(&req.user_id, req.active).await?;

        if result == 0 {
            return Err(AppError::NotFound("User not found".into()).into());
        }

        if !req.active {
            // Blacklist all access tokens for this user issued before now
            let now_ts = Utc::now().timestamp().to_string();
            self.cache
                .set(
                    &format!("blacklist_user:{}", req.user_id),
                    &now_ts,
                    Duration::from_secs(self.jwt.access_expiry_secs()),
                )
                .await;
            let _ = self.repo.delete_all_sessions(&req.user_id).await;
        }

        let action = if req.active { "activated" } else { "banned" };
        self.audit_event(
            &admin_id,
            "admin_ban",
            &ip,
            &user_agent,
            Some(format!("target={} action={}", req.user_id, action)),
        )
        .await;
        info!(admin = %admin_id, target_user = %req.user_id, action, "Admin action");

        Ok(Response::new(BanUserResponse {
            success: true,
            message: format!("User {}", action),
        }))
    }

    // ── Admin: Change User Role ──────────────────────────────────

    async fn change_user_role(
        &self,
        request: Request<ChangeUserRoleRequest>,
    ) -> Result<Response<ChangeUserRoleResponse>, Status> {
        let user_agent = extract_user_agent(&request);
        let ip = extract_ip(&request);
        let (admin_id, _) = require_admin(&request)?;
        let req = request.into_inner();

        if req.user_id == admin_id {
            return Err(AppError::InvalidArgument("Cannot change your own role".into()).into());
        }

        let result = self.repo.set_role(&req.user_id, &req.role).await?;

        if result == 0 {
            return Err(AppError::NotFound("User not found".into()).into());
        }

        self.audit_event(
            &admin_id,
            "admin_role_change",
            &ip,
            &user_agent,
            Some(format!("target={} role={}", req.user_id, req.role)),
        )
        .await;
        info!(admin = %admin_id, target_user = %req.user_id, role = %req.role, "Role changed");

        Ok(Response::new(ChangeUserRoleResponse {
            success: true,
            message: format!("Role changed to {}", req.role),
        }))
    }

    // ── Health Check ─────────────────────────────────────────────

    async fn get_health(
        &self,
        _request: Request<GetHealthRequest>,
    ) -> Result<Response<GetHealthResponse>, Status> {
        // Ping PostgreSQL
        let healthy = self.repo.ping().await;

        let uptime = self.start_time.elapsed();
        let hours = uptime.as_secs() / 3600;
        let mins = (uptime.as_secs() % 3600) / 60;
        let secs = uptime.as_secs() % 60;

        Ok(Response::new(GetHealthResponse {
            healthy,
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime: format!("{}h {}m {}s", hours, mins, secs),
        }))
    }

    // ── Admin: List Audit Logs ───────────────────────────────────

    async fn list_audit_logs(
        &self,
        request: Request<ListAuditLogsRequest>,
    ) -> Result<Response<ListAuditLogsResponse>, Status> {
        require_admin(&request)?;
        let req = request.into_inner();

        let pag = crate::internal::utils::pagination::CursorPagination::from_proto(
            &req.cursor,
            req.page_size,
        );

        let user_id_filter = if req.user_id.is_empty() {
            None
        } else {
            Some(req.user_id.as_str())
        };
        let action_filter = if req.action.is_empty() {
            None
        } else {
            Some(req.action.as_str())
        };

        let total = self
            .repo
            .count_audit_logs(user_id_filter, action_filter)
            .await?;

        let limit = pag.fetch_limit();
        let logs_data = self
            .repo
            .find_audit_logs(user_id_filter, action_filter, limit)
            .await?;

        let has_more = logs_data.len() > pag.limit as usize;
        let mut audit_items = logs_data;
        if has_more {
            audit_items.pop();
        }

        let next_cursor = audit_items.last().map(|a| a.id.clone()).unwrap_or_default();

        let logs = audit_items
            .iter()
            .map(|a| {
                let created_at = Some(prost_types::Timestamp {
                    seconds: a.created_at.timestamp(),
                    nanos: a.created_at.timestamp_subsec_nanos() as i32,
                });

                AuditLogEntry {
                    id: a.id.clone(),
                    user_id: a.user_id.clone(),
                    action: a.action.clone(),
                    ip_address: a.ip_address.clone(),
                    user_agent: a.user_agent.clone(),
                    details: a.details.clone().unwrap_or_default(),
                    created_at,
                }
            })
            .collect();

        Ok(Response::new(ListAuditLogsResponse {
            logs,
            total_count: total,
            next_cursor,
            has_more,
        }))
    }
}
