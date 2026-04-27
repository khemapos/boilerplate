use std::sync::Arc;

use sqlx::PgPool;
use tracing::info;

use crate::internal::utils::broadcaster::NotificationBroadcaster;
use crate::internal::utils::cron::CronScheduler;
use crate::internal::utils::eventbus::EventBus;

/// Register all cron jobs and start the scheduler.
pub fn register_and_start(
    database: &PgPool,
    _event_bus: &Arc<EventBus>,
    broadcaster: &Arc<NotificationBroadcaster>,
    metrics_registry: Option<&prometheus::Registry>,
) -> CronScheduler {
    let mut cron = CronScheduler::new();

    if let Some(registry) = metrics_registry {
        cron.with_metrics(registry);
    }

    register_otp_cleanup(&mut cron, database);
    register_session_cleanup(&mut cron, database);
    register_audit_retention(&mut cron, database);
    register_broadcaster_cleanup(&mut cron, broadcaster);

    cron.start();
    info!(
        "Cron scheduler started (OTP/session cleanup 1h, audit retention 24h, broadcaster cleanup 5m)"
    );

    cron
}

fn register_otp_cleanup(cron: &mut CronScheduler, database: &PgPool) {
    let db = database.clone();
    cron.register(
        "expired-otp-cleanup",
        std::time::Duration::from_secs(3600),
        move || {
            let db = db.clone();
            async move {
                let result = sqlx::query("DELETE FROM otps WHERE expires_at < NOW()")
                    .execute(&db)
                    .await;
                match result {
                    Ok(r) => {
                        if r.rows_affected() > 0 {
                            tracing::info!(deleted = r.rows_affected(), "Expired OTPs cleaned up");
                        }
                        Ok(())
                    }
                    Err(e) => Err(format!("OTP cleanup failed: {}", e)),
                }
            }
        },
    );
}

fn register_session_cleanup(cron: &mut CronScheduler, database: &PgPool) {
    let db = database.clone();
    cron.register(
        "expired-session-cleanup",
        std::time::Duration::from_secs(3600),
        move || {
            let db = db.clone();
            async move {
                let result = sqlx::query("DELETE FROM sessions WHERE expires_at < NOW()")
                    .execute(&db)
                    .await;
                match result {
                    Ok(r) => {
                        if r.rows_affected() > 0 {
                            tracing::info!(
                                deleted = r.rows_affected(),
                                "Expired sessions cleaned up"
                            );
                        }
                        Ok(())
                    }
                    Err(e) => Err(format!("Session cleanup failed: {}", e)),
                }
            }
        },
    );
}

fn register_audit_retention(cron: &mut CronScheduler, database: &PgPool) {
    let db = database.clone();
    cron.register(
        "audit-log-retention",
        std::time::Duration::from_secs(86400),
        move || {
            let db = db.clone();
            async move {
                // Batch delete with LIMIT to prevent long-running transactions
                const BATCH_SIZE: i64 = 10_000;
                let mut total_deleted: u64 = 0;

                loop {
                    let result = sqlx::query(
                        "DELETE FROM audit_logs WHERE id IN (
                            SELECT id FROM audit_logs
                            WHERE created_at < NOW() - INTERVAL '90 days'
                            LIMIT $1
                        )",
                    )
                    .bind(BATCH_SIZE)
                    .execute(&db)
                    .await
                    .map_err(|e| format!("Audit log retention failed: {}", e))?;

                    let deleted = result.rows_affected();
                    total_deleted += deleted;

                    // Stop when batch is smaller than limit (all done)
                    if deleted < BATCH_SIZE as u64 {
                        break;
                    }

                    // Yield between batches to avoid starving other queries
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }

                if total_deleted > 0 {
                    tracing::info!(
                        deleted = total_deleted,
                        "Audit logs older than 90 days pruned"
                    );
                }
                Ok(())
            }
        },
    );
}

fn register_broadcaster_cleanup(
    cron: &mut CronScheduler,
    broadcaster: &Arc<NotificationBroadcaster>,
) {
    let bc = broadcaster.clone();
    cron.register(
        "broadcaster-channel-cleanup",
        std::time::Duration::from_secs(300), // every 5 min
        move || {
            let bc = bc.clone();
            async move {
                bc.cleanup_empty_channels().await;
                Ok(())
            }
        },
    );
}
