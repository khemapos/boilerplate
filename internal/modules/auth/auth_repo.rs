use chrono::Utc;
use sqlx::PgPool;
use ulid::Ulid;

use super::auth::{AuditLog, AuthUserModel, OtpRecord, SessionModel};
use crate::internal::utils::error::{AppError, AppResult};

/// Pure data-access layer for the auth module.
/// No gRPC types, no business logic — just PostgreSQL CRUD.
pub struct AuthRepo {
    pool: PgPool,
}

#[allow(dead_code)]
impl AuthRepo {
    pub fn new(pool: &PgPool) -> Self {
        Self { pool: pool.clone() }
    }

    // ─── Users ───────────────────────────────────────────────────

    pub async fn find_user_by_id(&self, id: &str) -> AppResult<AuthUserModel> {
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)?
            .ok_or_else(|| AppError::NotFound("User not found".into()))
    }

    pub async fn find_user_by_identifier(
        &self,
        identifier: &str,
    ) -> AppResult<Option<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>(
            "SELECT * FROM auth_users WHERE email = $1 OR username = $1 OR phone = $1",
        )
        .bind(identifier)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)
    }

    pub async fn find_user_by_email_or_username(
        &self,
        email: &str,
        username: &str,
    ) -> AppResult<Option<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>(
            "SELECT * FROM auth_users WHERE email = $1 OR username = $2",
        )
        .bind(email)
        .bind(username)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)
    }

    pub async fn find_user_by_email(&self, email: &str) -> AppResult<Option<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users WHERE email = $1")
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn find_user_by_phone(&self, phone: &str) -> AppResult<Option<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users WHERE phone = $1")
            .bind(phone)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn find_user_by_google_id(
        &self,
        google_id: &str,
    ) -> AppResult<Option<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users WHERE google_id = $1")
            .bind(google_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn insert_user(&self, user: &AuthUserModel) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO auth_users
               (id, email, username, password_hash, first_name, last_name, role,
                is_active, is_verified, phone, is_phone_verified, telegram_chat_id,
                totp_secret, totp_enabled, backup_codes, google_id, created_at, updated_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)"#,
        )
        .bind(&user.id)
        .bind(&user.email)
        .bind(&user.username)
        .bind(&user.password_hash)
        .bind(&user.first_name)
        .bind(&user.last_name)
        .bind(&user.role)
        .bind(user.is_active)
        .bind(user.is_verified)
        .bind(&user.phone)
        .bind(user.is_phone_verified)
        .bind(&user.telegram_chat_id)
        .bind(&user.totp_secret)
        .bind(user.totp_enabled)
        .bind(&user.backup_codes)
        .bind(&user.google_id)
        .bind(user.created_at)
        .bind(user.updated_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(())
    }

    pub async fn update_user(
        &self,
        id: &str,
        fields: Vec<(&str, Box<dyn SqlParam>)>,
    ) -> AppResult<u64> {
        // Build dynamic SET clause
        let mut sets = Vec::new();
        let mut idx = 1;
        for (field, _) in &fields {
            idx += 1;
            sets.push(format!("{} = ${}", field, idx));
        }
        let sql = format!("UPDATE auth_users SET {} WHERE id = $1", sets.join(", "));
        let mut query = sqlx::query(&sql).bind(id);
        for (_, val) in fields {
            query = val.bind_to(query);
        }
        let result = query.execute(&self.pool).await.map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    // ─── Type-safe field update methods ─────────────────────────

    pub async fn set_password_hash(&self, id: &str, hash: &str) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET password_hash = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(hash)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_verified(&self, id: &str, verified: bool) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET is_verified = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(verified)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_active(&self, id: &str, active: bool) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET is_active = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(active)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_role(&self, id: &str, role: &str) -> AppResult<u64> {
        let result =
            sqlx::query("UPDATE auth_users SET role = $2, updated_at = NOW() WHERE id = $1")
                .bind(id)
                .bind(role)
                .execute(&self.pool)
                .await
                .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_totp(
        &self,
        id: &str,
        secret: Option<&str>,
        enabled: bool,
        backup_codes: &serde_json::Value,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET totp_secret = $2, totp_enabled = $3, backup_codes = $4, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(secret)
        .bind(enabled)
        .bind(backup_codes)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_totp_enabled(&self, id: &str, enabled: bool) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET totp_enabled = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(enabled)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_backup_codes(
        &self,
        id: &str,
        codes: &serde_json::Value,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET backup_codes = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(codes)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_phone_verified(
        &self,
        id: &str,
        phone: &str,
        verified: bool,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET phone = $2, is_phone_verified = $3, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(phone)
        .bind(verified)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_telegram_chat_id(
        &self,
        id: &str,
        chat_id: Option<&str>,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET telegram_chat_id = $2, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(chat_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn set_google_id_verified(
        &self,
        id: &str,
        google_id: &str,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE auth_users SET google_id = $2, is_verified = true, updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .bind(google_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn delete_user(&self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM auth_users WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| {
                if let sqlx::Error::Database(ref db_err) = e {
                    if db_err.code().as_deref() == Some("23503") {
                        return AppError::FailedPrecondition(
                            "Cannot delete account: user still owns active resources. Transfer or delete them first.".into(),
                        );
                    }
                }
                AppError::from(e)
            })?;
        Ok(())
    }

    pub async fn count_users_active(&self) -> AppResult<i32> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auth_users WHERE is_active = true")
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::from)?;
        Ok(row.0 as i32)
    }

    pub async fn find_users(&self, limit: i64) -> AppResult<Vec<AuthUserModel>> {
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users ORDER BY id LIMIT $1")
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn find_users_by_ids(&self, ids: &[&str]) -> AppResult<Vec<AuthUserModel>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let ids_owned: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        sqlx::query_as::<_, AuthUserModel>("SELECT * FROM auth_users WHERE id = ANY($1)")
            .bind(&ids_owned)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::from)
    }

    // ─── Sessions ────────────────────────────────────────────────

    pub async fn insert_session(&self, session: &SessionModel) -> AppResult<()> {
        let _ = sqlx::query(
            r#"INSERT INTO sessions
               (id, user_id, refresh_token_hash, user_agent, ip_address, device_info, created_at, expires_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"#,
        )
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(&session.refresh_token_hash)
        .bind(&session.user_agent)
        .bind(&session.ip_address)
        .bind(&session.device_info)
        .bind(session.created_at)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await;
        Ok(())
    }

    /// Find session by refresh token hash.
    pub async fn find_session_by_token_hash(
        &self,
        token_hash: &str,
    ) -> AppResult<Option<SessionModel>> {
        sqlx::query_as::<_, SessionModel>("SELECT * FROM sessions WHERE refresh_token_hash = $1")
            .bind(token_hash)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn update_session_token(&self, session_id: &str, new_hash: &str) -> AppResult<()> {
        sqlx::query("UPDATE sessions SET refresh_token_hash = $2 WHERE id = $1")
            .bind(session_id)
            .bind(new_hash)
            .execute(&self.pool)
            .await
            .map_err(AppError::from)?;
        Ok(())
    }

    pub async fn delete_session(&self, session_id: &str, user_id: &str) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
            .bind(session_id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn delete_sessions_by_token_hash(&self, token_hash: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM sessions WHERE refresh_token_hash = $1")
            .bind(token_hash)
            .execute(&self.pool)
            .await
            .map_err(AppError::from)?;
        Ok(())
    }

    pub async fn delete_all_sessions(&self, user_id: &str) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn delete_sessions_except(
        &self,
        user_id: &str,
        exclude_token_hash: &str,
    ) -> AppResult<u64> {
        let result =
            sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND refresh_token_hash != $2")
                .bind(user_id)
                .bind(exclude_token_hash)
                .execute(&self.pool)
                .await
                .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn list_sessions(&self, user_id: &str) -> AppResult<Vec<SessionModel>> {
        sqlx::query_as::<_, SessionModel>("SELECT * FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::from)
    }

    /// Delete all sessions for a user (raw, ignores errors). Used in ban/password reset.
    pub async fn delete_all_sessions_raw(&self, user_id: &str) {
        let _ = sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await;
    }

    // ─── OTPs ────────────────────────────────────────────────────

    pub async fn insert_otp(&self, otp: &OtpRecord) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO otps (id, phone, code, purpose, pending_user, expires_at, created_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7)"#,
        )
        .bind(&otp.id)
        .bind(&otp.phone)
        .bind(&otp.code)
        .bind(&otp.purpose)
        .bind(&otp.pending_user)
        .bind(otp.expires_at)
        .bind(otp.created_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(())
    }

    pub async fn find_otp_by_phone_and_purpose(
        &self,
        phone: &str,
        purpose: &str,
    ) -> AppResult<Option<OtpRecord>> {
        sqlx::query_as::<_, OtpRecord>(
            "SELECT * FROM otps WHERE phone = $1 AND purpose = $2 AND expires_at > NOW() ORDER BY created_at DESC LIMIT 1",
        )
        .bind(phone)
        .bind(purpose)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)
    }

    pub async fn find_otp_by_id(&self, id: &str) -> AppResult<Option<OtpRecord>> {
        sqlx::query_as::<_, OtpRecord>("SELECT * FROM otps WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)
    }

    pub async fn delete_otp(&self, id: &str) -> AppResult<()> {
        let _ = sqlx::query("DELETE FROM otps WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await;
        Ok(())
    }

    pub async fn delete_otps_by_phone(&self, phone: &str, purpose: &str) -> AppResult<()> {
        let _ = sqlx::query("DELETE FROM otps WHERE phone = $1 AND purpose = $2")
            .bind(phone)
            .bind(purpose)
            .execute(&self.pool)
            .await;
        Ok(())
    }

    // ─── Audit Logs ──────────────────────────────────────────────

    pub async fn insert_audit(
        &self,
        user_id: &str,
        action: &str,
        ip: &str,
        ua: &str,
        details: Option<String>,
    ) {
        let log = AuditLog {
            id: Ulid::new().to_string(),
            user_id: user_id.to_string(),
            action: action.to_string(),
            ip_address: ip.to_string(),
            user_agent: ua.to_string(),
            details,
            created_at: Utc::now(),
        };
        let _ = sqlx::query(
            r#"INSERT INTO audit_logs (id, user_id, action, ip_address, user_agent, details, created_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7)"#,
        )
        .bind(&log.id)
        .bind(&log.user_id)
        .bind(&log.action)
        .bind(&log.ip_address)
        .bind(&log.user_agent)
        .bind(&log.details)
        .bind(log.created_at)
        .execute(&self.pool)
        .await;
    }

    pub async fn count_audit_logs(
        &self,
        user_id: Option<&str>,
        action: Option<&str>,
    ) -> AppResult<i32> {
        let mut sql = String::from("SELECT COUNT(*) FROM audit_logs WHERE true");
        let mut binds: Vec<String> = Vec::new();
        if let Some(uid) = user_id {
            binds.push(uid.to_string());
            sql.push_str(&format!(" AND user_id = ${}", binds.len()));
        }
        if let Some(act) = action {
            binds.push(act.to_string());
            sql.push_str(&format!(" AND action = ${}", binds.len()));
        }
        let mut query = sqlx::query_as::<_, (i64,)>(&sql);
        for b in &binds {
            query = query.bind(b);
        }
        let row = query.fetch_one(&self.pool).await.map_err(AppError::from)?;
        Ok(row.0 as i32)
    }

    pub async fn find_audit_logs(
        &self,
        user_id: Option<&str>,
        action: Option<&str>,
        limit: i64,
    ) -> AppResult<Vec<AuditLog>> {
        let mut sql = String::from("SELECT * FROM audit_logs WHERE true");
        let mut binds: Vec<String> = Vec::new();
        if let Some(uid) = user_id {
            binds.push(uid.to_string());
            sql.push_str(&format!(" AND user_id = ${}", binds.len()));
        }
        if let Some(act) = action {
            binds.push(act.to_string());
            sql.push_str(&format!(" AND action = ${}", binds.len()));
        }
        binds.push(limit.to_string());
        sql.push_str(&format!(" ORDER BY created_at DESC LIMIT ${}", binds.len()));

        // Use dynamic query since bind count varies
        let mut query = sqlx::query_as::<_, AuditLog>(&sql);
        for b in &binds {
            query = query.bind(b);
        }
        query.fetch_all(&self.pool).await.map_err(AppError::from)
    }

    // ─── Health ──────────────────────────────────────────────────

    pub async fn ping(&self) -> bool {
        sqlx::query("SELECT 1").execute(&self.pool).await.is_ok()
    }

    // ─── Pool access ─────────────────────────────────────────────

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

// ─── Dynamic SQL parameter trait ─────────────────────────────────

/// Trait to support dynamic parameter binding in update queries.
pub trait SqlParam: Send {
    fn bind_to<'q>(
        self: Box<Self>,
        query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    ) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;
}

impl SqlParam for String {
    fn bind_to<'q>(
        self: Box<Self>,
        query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    ) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
        query.bind(*self)
    }
}

impl SqlParam for bool {
    fn bind_to<'q>(
        self: Box<Self>,
        query: sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>,
    ) -> sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments> {
        query.bind(*self)
    }
}
