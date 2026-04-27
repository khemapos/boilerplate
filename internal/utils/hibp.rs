use reqwest::Client;
use sha1::{Digest, Sha1};
use tracing::warn;

/// Check if a password appears in known data breaches using the
/// Have I Been Pwned k-Anonymity API.
///
/// Only the first 5 characters of the SHA-1 hash are sent to the API,
/// so the full password hash is never exposed.
///
/// Returns `(breached, count)`. On network errors, returns `(false, 0)`
/// so registration is never blocked by an unreachable API.
#[allow(dead_code)]
pub async fn check_password_breach(password: &str) -> (bool, u32) {
    let mut hasher = Sha1::new();
    hasher.update(password.as_bytes());
    let hash = format!("{:X}", hasher.finalize());

    let prefix = &hash[..5];
    let suffix = &hash[5..];

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| Client::new());

    let url = format!("https://api.pwnedpasswords.com/range/{prefix}");
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(e) => {
            warn!(error=%e, "HIBP API unreachable, skipping breach check");
            return (false, 0);
        }
    };

    if !resp.status().is_success() {
        return (false, 0);
    }

    let body = match resp.text().await {
        Ok(b) => b,
        Err(_) => return (false, 0),
    };

    for line in body.lines() {
        if let Some((hash_suffix, count_str)) = line.split_once(':') {
            if hash_suffix.eq_ignore_ascii_case(suffix) {
                let count = count_str.trim().parse::<u32>().unwrap_or(0);
                return (true, count);
            }
        }
    }

    (false, 0)
}
