use std::time::Duration;
use tokio::time::sleep;
use tracing::warn;

/// Configuration for retry with exponential backoff.
#[derive(Clone)]
pub struct RetryConfig {
    pub max_retries: u32,
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    pub multiplier: f64,
    pub jitter: bool,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            initial_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(30),
            multiplier: 2.0,
            jitter: true,
        }
    }
}

/// Execute a fallible async closure with exponential backoff.
///
/// ```ignore
/// let result = retry(RetryConfig::default(), || async {
///     send_email(&to, &subject, &body).await
/// }).await;
/// ```
pub async fn retry<F, Fut, T, E>(config: RetryConfig, mut f: F) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    let mut last_err: Option<E> = None;

    for attempt in 0..=config.max_retries {
        match f().await {
            Ok(val) => return Ok(val),
            Err(e) => {
                if attempt == config.max_retries {
                    last_err = Some(e);
                    break;
                }
                warn!(attempt = attempt + 1, max = config.max_retries, error = %e, "retrying after error");
                let backoff = calculate_backoff(attempt, &config);
                sleep(backoff).await;
                last_err = Some(e);
            }
        }
    }

    Err(last_err.unwrap())
}

/// Quick retry with defaults.
#[allow(dead_code)]
pub async fn retry_default<F, Fut, T, E>(f: F) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    retry(RetryConfig::default(), f).await
}

fn calculate_backoff(attempt: u32, config: &RetryConfig) -> Duration {
    let base = config.initial_backoff.as_secs_f64() * config.multiplier.powi(attempt as i32);
    let capped = base.min(config.max_backoff.as_secs_f64());

    let final_ms = if config.jitter {
        let jitter = rand_jitter() * capped * 0.3; // 0-30% jitter
        ((capped + jitter) * 1000.0) as u64
    } else {
        (capped * 1000.0) as u64
    };

    Duration::from_millis(final_ms)
}

/// Simple pseudo-random jitter [0.0, 1.0) without pulling in extra deps.
fn rand_jitter() -> f64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::time::SystemTime;

    let mut hasher = DefaultHasher::new();
    SystemTime::now().hash(&mut hasher);
    std::thread::current().id().hash(&mut hasher);
    (hasher.finish() % 10000) as f64 / 10000.0
}
