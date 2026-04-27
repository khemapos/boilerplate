use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::PgPool;
use tokio::sync::RwLock;
use tracing::{error, info, warn};
use ulid::Ulid;

type HmacSha256 = Hmac<Sha256>;

/// A registered webhook stored in PostgreSQL.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WebhookRegistration {
    pub id: String,
    pub url: String,
    pub events: sqlx::types::Json<Vec<String>>,
    pub secret: String,
    pub is_active: bool,
    pub created_at: chrono::DateTime<Utc>,
}

/// Payload envelope sent to webhook receivers.
#[derive(Debug, Serialize)]
pub struct WebhookPayload {
    pub event: String,
    pub data: serde_json::Value,
    pub timestamp: String,
    pub webhook_id: String,
}

/// Manages webhook registration, caching, and async dispatch.
pub struct WebhookManager {
    pool: PgPool,
    client: reqwest::Client,
    cache: Arc<RwLock<Option<Vec<WebhookRegistration>>>>,
}

impl WebhookManager {
    pub fn new(pool: &PgPool) -> Self {
        Self {
            pool: pool.clone(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("Failed to build HTTP client"),
            cache: Arc::new(RwLock::new(None)),
        }
    }

    /// Register a new webhook.
    pub async fn register(
        &self,
        url: &str,
        events: Vec<String>,
        secret: &str,
    ) -> Result<String, String> {
        let id = Ulid::new().to_string();
        sqlx::query(
            "INSERT INTO webhooks (id, url, events, secret, is_active, created_at)
             VALUES ($1, $2, $3, $4, true, NOW())",
        )
        .bind(&id)
        .bind(url)
        .bind(sqlx::types::Json(&events))
        .bind(secret)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to register webhook: {}", e))?;
        self.invalidate_cache().await;
        Ok(id)
    }

    /// Delete a webhook by ID.
    pub async fn delete(&self, id: &str) -> Result<(), String> {
        let result = sqlx::query("DELETE FROM webhooks WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete webhook: {}", e))?;
        if result.rows_affected() == 0 {
            return Err("Webhook not found".into());
        }
        self.invalidate_cache().await;
        Ok(())
    }

    /// List all webhooks.
    pub async fn list(&self) -> Result<Vec<WebhookRegistration>, String> {
        sqlx::query_as::<_, WebhookRegistration>("SELECT * FROM webhooks")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list webhooks: {}", e))
    }

    /// Dispatch an event to all matching webhooks asynchronously.
    pub fn dispatch(&self, event: &str, data: serde_json::Value) {
        let event = event.to_string();
        let client = self.client.clone();
        let cache = self.cache.clone();
        let pool = self.pool.clone();

        tokio::spawn(async move {
            let hooks = get_active_hooks(&cache, &pool).await;
            for hook in hooks {
                if !matches_event(&hook.events.0, &event) {
                    continue;
                }
                let client = client.clone();
                let event = event.clone();
                let data = data.clone();
                tokio::spawn(async move {
                    deliver(&client, &hook, &event, &data).await;
                });
            }
        });
    }

    async fn invalidate_cache(&self) {
        let mut cache = self.cache.write().await;
        *cache = None;
    }
}

async fn get_active_hooks(
    cache: &Arc<RwLock<Option<Vec<WebhookRegistration>>>>,
    pool: &PgPool,
) -> Vec<WebhookRegistration> {
    // Check cache
    {
        let cached = cache.read().await;
        if let Some(ref hooks) = *cached {
            return hooks.clone();
        }
    }

    // Load from DB
    let hooks: Vec<WebhookRegistration> = match sqlx::query_as::<_, WebhookRegistration>(
        "SELECT * FROM webhooks WHERE is_active = true",
    )
    .fetch_all(pool)
    .await
    {
        Ok(h) => h,
        Err(e) => {
            error!(error = %e, "Failed to load webhooks");
            return vec![];
        }
    };

    // Update cache
    {
        let mut cached = cache.write().await;
        *cached = Some(hooks.clone());
    }

    hooks
}

/// Compute HMAC-SHA256 signature for webhook payload verification.
fn compute_signature(secret: &str, body: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC can take key of any size");
    mac.update(body);
    let result = mac.finalize();
    hex::encode(result.into_bytes())
}

async fn deliver(
    client: &reqwest::Client,
    hook: &WebhookRegistration,
    event: &str,
    data: &serde_json::Value,
) {
    let payload = WebhookPayload {
        event: event.to_string(),
        data: data.clone(),
        timestamp: Utc::now().to_rfc3339(),
        webhook_id: hook.id.clone(),
    };

    let body = match serde_json::to_vec(&payload) {
        Ok(b) => b,
        Err(e) => {
            error!(error = %e, "Webhook marshal error");
            return;
        }
    };

    // Retry up to 3 times with exponential backoff
    for attempt in 0..3u32 {
        let mut req = client
            .post(&hook.url)
            .header("Content-Type", "application/json")
            .header("X-Webhook-Event", event);

        if !hook.secret.is_empty() {
            // HMAC-SHA256 signature for payload verification (like Stripe/GitHub)
            let sig = compute_signature(&hook.secret, &body);
            req = req
                .header("X-Webhook-Signature", format!("sha256={}", sig))
                .header("X-Webhook-Timestamp", &payload.timestamp);
        }

        match req.body(body.clone()).send().await {
            Ok(resp) if resp.status().is_success() || resp.status().is_redirection() => {
                info!(event = %event, url = %hook.url, "Webhook delivered");
                return;
            }
            Ok(resp) => {
                warn!(event = %event, url = %hook.url, status = %resp.status(), attempt, "Webhook HTTP error");
            }
            Err(e) => {
                warn!(event = %event, url = %hook.url, error = %e, attempt, "Webhook request failed");
            }
        }

        // Exponential backoff: 1s, 2s, 4s
        tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
    }

    error!(event = %event, url = %hook.url, "Webhook delivery failed after 3 retries");
}

fn matches_event(subscribed: &[String], event: &str) -> bool {
    subscribed.iter().any(|e| e == event || e == "*")
}
