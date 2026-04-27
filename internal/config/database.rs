use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};
use std::time::Duration;
use tracing::info;

use super::env::AppConfig;

/// Ensure the target database exists, creating it if necessary.
async fn ensure_database_exists(database_url: &str) {
    // Parse the database name from the URL
    // Format: postgres://user:pass@host:port/dbname
    let db_name = database_url
        .rsplit('/')
        .next()
        .and_then(|s| s.split('?').next()) // strip query params
        .unwrap_or("anachak_dev");

    // Build a URL pointing to the default `postgres` database
    let maintenance_url = if let Some(base) = database_url.rfind('/') {
        format!("{}/postgres", &database_url[..base])
    } else {
        format!("{}/postgres", database_url)
    };

    // Connect to the maintenance database
    let maintenance_pool = match PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&maintenance_url)
        .await
    {
        Ok(pool) => pool,
        Err(e) => {
            tracing::warn!(
                error = %e,
                "Could not connect to 'postgres' database to auto-create — \
                 will try connecting directly"
            );
            return;
        }
    };

    // Check if the database already exists
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(db_name)
            .fetch_one(&maintenance_pool)
            .await
            .unwrap_or(true); // assume it exists on error

    if !exists {
        // CREATE DATABASE cannot run inside a transaction, use execute directly
        let create_sql = format!("CREATE DATABASE \"{}\"", db_name);
        if let Err(e) = maintenance_pool.execute(create_sql.as_str()).await {
            tracing::error!(db = db_name, error = %e, "Failed to auto-create database");
        } else {
            info!(db = db_name, "Auto-created database");
        }
    }

    maintenance_pool.close().await;
}

/// Initialize PostgreSQL connection pool.
///
/// # Panics
/// Panics if the connection fails after auto-create attempt.
pub async fn init_db(config: &AppConfig) -> PgPool {
    // Auto-create the database if it doesn't exist
    ensure_database_exists(&config.database_url).await;

    let pool = PgPoolOptions::new()
        .min_connections(5)
        .max_connections(50)
        .acquire_timeout(Duration::from_secs(5))
        .idle_timeout(Duration::from_secs(300))
        .connect(&config.database_url)
        .await
        .expect("Failed to connect to PostgreSQL — is the server running?");

    // Verify connectivity
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .expect("Failed to ping PostgreSQL");

    crate::internal::utils::logger::log_connection("PostgreSQL", true);

    // Run embedded migrations (with advisory lock for multi-replica safety)
    // The lock ID is a hash of "anachak_migrations" to avoid conflicts
    const MIGRATION_LOCK_ID: i64 = 0x616E616368616B; // "anachak" in hex

    // Use try_advisory_lock with retry to avoid hanging on stale locks
    let mut locked = false;
    for attempt in 1..=10 {
        let acquired: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1)")
            .bind(MIGRATION_LOCK_ID)
            .fetch_one(&pool)
            .await
            .unwrap_or(false);
        if acquired {
            locked = true;
            break;
        }
        tracing::warn!(
            attempt,
            "Migration lock held by another process, retrying in 500ms..."
        );
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    if !locked {
        tracing::warn!("Could not acquire migration lock after 5s — running migrations anyway");
    }

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("Failed to run database migrations");

    if locked {
        sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(MIGRATION_LOCK_ID)
            .execute(&pool)
            .await
            .expect("Failed to release migration advisory lock");
    }

    info!("Database migrations applied successfully");

    // Seed super admin from env vars
    seed_super_admin(&pool).await;

    pool
}

/// Seed a super_admin user from environment variables if one doesn't exist yet.
async fn seed_super_admin(pool: &PgPool) {
    let email = std::env::var("SUPER_ADMIN_EMAIL").unwrap_or_default();
    let username = std::env::var("SUPER_ADMIN_USERNAME").unwrap_or_default();
    let password = std::env::var("SUPER_ADMIN_PASSWORD").unwrap_or_default();

    if email.is_empty() || username.is_empty() || password.is_empty() {
        tracing::debug!("SUPER_ADMIN_* env vars not set — skipping super admin seed");
        return;
    }

    // Check if any super_admin already exists
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM auth_users WHERE role = 'super_admin')")
            .fetch_one(pool)
            .await
            .unwrap_or(true);

    if exists {
        tracing::debug!("Super admin already exists — skipping seed");
        return;
    }

    // Hash the password
    let password_hash = crate::internal::utils::password::hash_password(&password)
        .expect("Failed to hash super admin password");

    let id = ulid::Ulid::new().to_string();

    let result = sqlx::query(
        r#"INSERT INTO auth_users (id, email, username, password_hash, first_name, last_name, role, is_active, is_verified, backup_codes)
           VALUES ($1, $2, $3, $4, 'Super', 'Admin', 'super_admin', true, true, '[]')
           ON CONFLICT (email) DO NOTHING"#,
    )
    .bind(&id)
    .bind(&email)
    .bind(&username)
    .bind(&password_hash)
    .execute(pool)
    .await;

    match result {
        Ok(r) if r.rows_affected() > 0 => {
            info!(email = %email, username = %username, "✅ Super admin seeded successfully");
        }
        Ok(_) => {
            tracing::debug!(email = %email, "Super admin email already exists");
        }
        Err(e) => {
            tracing::error!(error = %e, "Failed to seed super admin");
        }
    }
}
