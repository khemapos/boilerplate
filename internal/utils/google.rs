use reqwest::Client;
use serde::Deserialize;
use tracing::error;

/// Google OAuth token verifier.
pub struct GoogleAuth {
    client: Client,
    client_id: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct GoogleTokenInfo {
    pub sub: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<String>,
    pub name: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub picture: Option<String>,
    pub aud: Option<String>,
}

impl GoogleAuth {
    pub fn new(client_id: &str) -> Self {
        Self {
            client: Client::new(),
            client_id: client_id.to_string(),
        }
    }

    pub fn is_configured(&self) -> bool {
        !self.client_id.is_empty()
    }

    /// Verify a Google ID token and return the token info.
    /// Uses Google's tokeninfo endpoint to validate.
    pub async fn verify_id_token(&self, id_token: &str) -> Result<GoogleTokenInfo, String> {
        if !self.is_configured() {
            return Err("Google OAuth not configured".to_string());
        }

        let url = format!(
            "https://oauth2.googleapis.com/tokeninfo?id_token={}",
            id_token
        );

        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {}", e))?;

        if !resp.status().is_success() {
            let text = resp.text().await.unwrap_or_default();
            error!(body = %text, "Google token verification failed");
            return Err("Invalid Google credential".to_string());
        }

        let info: GoogleTokenInfo = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse Google response: {}", e))?;

        // Verify audience matches our client ID
        if let Some(aud) = &info.aud {
            if aud != &self.client_id {
                return Err("Token audience mismatch".to_string());
            }
        }

        Ok(info)
    }
}
