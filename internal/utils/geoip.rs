use parking_lot::Mutex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tracing::warn;

/// GeoIP lookup result.
#[derive(Debug, Clone, Deserialize)]
pub struct GeoIpResult {
    pub country: String,
    pub country_code: String,
    pub city: String,
    pub region: String,
    pub isp: String,
    #[serde(rename = "ip")]
    pub query: String,
}

/// Shared HTTP client — created once, reused for all lookups.
fn shared_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .expect("Failed to build GeoIP HTTP client")
    })
}

/// Simple in-memory TTL cache for GeoIP results.
struct GeoCache {
    entries: HashMap<String, (Instant, GeoIpResult)>,
    ttl: Duration,
}

impl GeoCache {
    fn new(ttl: Duration) -> Self {
        Self {
            entries: HashMap::new(),
            ttl,
        }
    }

    fn get(&mut self, ip: &str) -> Option<GeoIpResult> {
        if let Some((inserted, result)) = self.entries.get(ip) {
            if inserted.elapsed() < self.ttl {
                return Some(result.clone());
            }
            self.entries.remove(ip);
        }
        None
    }

    fn insert(&mut self, ip: String, result: GeoIpResult) {
        // Evict stale entries periodically (simple strategy)
        if self.entries.len() > 10_000 {
            self.entries
                .retain(|_, (inserted, _)| inserted.elapsed() < self.ttl);
        }
        self.entries.insert(ip, (Instant::now(), result));
    }
}

static GEO_CACHE: OnceLock<Mutex<GeoCache>> = OnceLock::new();

fn cache() -> &'static Mutex<GeoCache> {
    GEO_CACHE.get_or_init(|| Mutex::new(GeoCache::new(Duration::from_secs(86400))))
}

/// Resolve an IP address to a geographic location.
/// Returns `None` on any error — fails open, never blocks the caller.
pub async fn lookup(ip: &str) -> Option<GeoIpResult> {
    // Skip private/local IPs
    if ip.is_empty() || ip == "127.0.0.1" || ip == "::1" || ip == "localhost" || ip == "unknown" {
        return None;
    }

    // Check cache first
    if let Some(cached) = cache().lock().get(ip) {
        return Some(cached);
    }

    // Use HTTPS endpoint (ipwho.is — free, no API key, HTTPS)
    let url = format!(
        "https://ipwho.is/{}?fields=country,country_code,city,region,isp,ip",
        ip
    );

    let result = shared_client()
        .get(&url)
        .send()
        .await
        .ok()?
        .json::<GeoIpResult>()
        .await
        .ok()?;

    if result.country.is_empty() {
        warn!(ip = %ip, "GeoIP lookup returned empty country");
        return None;
    }

    // Cache the result
    cache().lock().insert(ip.to_string(), result.clone());

    Some(result)
}

