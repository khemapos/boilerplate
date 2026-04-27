use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use sqlx::PgPool;
use tokio::sync::RwLock;
use tracing::{error, info};

#[derive(Debug, Deserialize, sqlx::FromRow)]
struct FlagDoc {
    key: String,
    #[allow(dead_code)]
    enabled: bool,
}

/// In-memory feature flag manager backed by PostgreSQL.
/// Flags are cached in memory and refreshed periodically.
///
/// ```ignore
/// let flags = FeatureFlagManager::new(&pool);
/// flags.spawn_refresh(60); // reload every 60s
///
/// if flags.is_enabled("hibp_check").await {
///     check_password_breach(&password).await;
/// }
/// ```
pub struct FeatureFlagManager {
    pool: PgPool,
    flags: Arc<RwLock<HashMap<String, bool>>>,
}

impl FeatureFlagManager {
    pub fn new(pool: &PgPool) -> Arc<Self> {
        let mgr = Arc::new(Self {
            pool: pool.clone(),
            flags: Arc::new(RwLock::new(HashMap::new())),
        });

        // Initial load
        let m = mgr.clone();
        tokio::spawn(async move { m.reload().await });

        mgr
    }

    /// Spawn a background task that refreshes flags every `interval_secs`.
    pub fn spawn_refresh(self: &Arc<Self>, interval_secs: u64) {
        let mgr = self.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(interval_secs));
            loop {
                interval.tick().await;
                mgr.reload().await;
            }
        });
    }

    /// O(1) in-memory lookup — safe for hot paths.
    pub async fn is_enabled(&self, key: &str) -> bool {
        let flags = self.flags.read().await;
        flags.get(key).copied().unwrap_or(false)
    }

    /// Create or update a feature flag.
    pub async fn set(
        &self,
        key: &str,
        enabled: bool,
        description: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO feature_flags (key, enabled, description, updated_at)
             VALUES ($1, $2, $3, NOW())
             ON CONFLICT (key) DO UPDATE SET
               enabled = $2, description = $3, updated_at = NOW()",
        )
        .bind(key)
        .bind(enabled)
        .bind(description)
        .execute(&self.pool)
        .await?;

        let mut flags = self.flags.write().await;
        flags.insert(key.to_string(), enabled);
        info!(key=%key, enabled=%enabled, "feature flag updated");
        Ok(())
    }

    /// Delete a feature flag.
    #[allow(dead_code)]
    pub async fn delete(&self, key: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM feature_flags WHERE key = $1")
            .bind(key)
            .execute(&self.pool)
            .await?;
        let mut flags = self.flags.write().await;
        flags.remove(key);
        Ok(())
    }

    /// Reload all flags from DB into memory.
    async fn reload(&self) {
        match sqlx::query_as::<_, (String, bool)>("SELECT key, enabled FROM feature_flags")
            .fetch_all(&self.pool)
            .await
        {
            Ok(rows) => {
                let mut new_flags = HashMap::new();
                for (key, enabled) in rows {
                    new_flags.insert(key, enabled);
                }
                let count = new_flags.len();
                let mut flags = self.flags.write().await;
                *flags = new_flags;
                if count > 0 {
                    tracing::debug!(count, "feature flags reloaded");
                }
            }
            Err(e) => {
                error!(error=%e, "failed to reload feature flags");
            }
        }
    }
}

// ── Well-known flag keys ─────────────────────────────────────────────────

/// Enable Have I Been Pwned breach checking on registration/password change.
pub const FLAG_HIBP_CHECK: &str = "hibp_check";
/// Enforce 2FA for all users.
pub const FLAG_ENFORCE_2FA: &str = "enforce_2fa";
/// Enable new user registration (kill switch).
pub const FLAG_REGISTRATION_OPEN: &str = "registration_open";
/// Enable password strength validation.
pub const FLAG_PASSWORD_STRENGTH: &str = "password_strength";
