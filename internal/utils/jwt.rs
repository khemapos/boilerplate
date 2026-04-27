use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, TokenData, Validation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String,  // user id
    pub role: String, // user role
    pub exp: usize,   // expiration (unix timestamp)
    pub iat: usize,   // issued at (unix timestamp)
    pub kind: String, // "access" or "refresh"
}

pub struct JwtManager {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    /// Optional previous decoding key for zero-downtime secret rotation.
    /// Set via `JWT_SECRET_PREVIOUS` env var. Tokens signed with the old secret
    /// are still accepted until they expire, but new tokens are always signed
    /// with the current secret.
    previous_decoding_key: Option<DecodingKey>,
    access_expiry_secs: u64,
    refresh_expiry_secs: u64,
}

impl JwtManager {
    pub fn new(secret: &str, access_expiry_secs: u64, refresh_expiry_secs: u64) -> Self {
        Self {
            encoding_key: EncodingKey::from_secret(secret.as_bytes()),
            decoding_key: DecodingKey::from_secret(secret.as_bytes()),
            previous_decoding_key: None,
            access_expiry_secs,
            refresh_expiry_secs,
        }
    }

    /// Enable graceful secret rotation by accepting tokens signed with the previous secret.
    pub fn with_previous_secret(mut self, previous: &str) -> Self {
        if !previous.is_empty() {
            self.previous_decoding_key = Some(DecodingKey::from_secret(previous.as_bytes()));
        }
        self
    }

    /// Create a new access + refresh token pair.
    pub fn create_token_pair(
        &self,
        user_id: &str,
        role: &str,
    ) -> Result<(String, String, i64), String> {
        let access = self.create_token(user_id, role, "access", self.access_expiry_secs)?;
        let refresh = self.create_token(user_id, role, "refresh", self.refresh_expiry_secs)?;
        Ok((access, refresh, self.access_expiry_secs as i64))
    }

    /// Create a single JWT token.
    fn create_token(
        &self,
        user_id: &str,
        role: &str,
        kind: &str,
        expiry_secs: u64,
    ) -> Result<String, String> {
        let now = Utc::now().timestamp() as usize;
        let claims = Claims {
            sub: user_id.to_string(),
            role: role.to_string(),
            exp: now + expiry_secs as usize,
            iat: now,
            kind: kind.to_string(),
        };
        encode(&Header::default(), &claims, &self.encoding_key)
            .map_err(|e| format!("Failed to create token: {}", e))
    }

    /// Validate and decode an access token.
    pub fn validate_access_token(&self, token: &str) -> Result<Claims, String> {
        let data = self.decode_token(token)?;
        if data.claims.kind != "access" {
            return Err("Expected access token".to_string());
        }
        Ok(data.claims)
    }

    /// Validate and decode a refresh token.
    pub fn validate_refresh_token(&self, token: &str) -> Result<Claims, String> {
        let data = self.decode_token(token)?;
        if data.claims.kind != "refresh" {
            return Err("Expected refresh token".to_string());
        }
        Ok(data.claims)
    }

    pub fn access_expiry_secs(&self) -> u64 {
        self.access_expiry_secs
    }

    pub fn refresh_expiry_secs(&self) -> u64 {
        self.refresh_expiry_secs
    }

    fn decode_token(&self, token: &str) -> Result<TokenData<Claims>, String> {
        let validation = Validation::default();

        // Try current secret first
        match decode::<Claims>(token, &self.decoding_key, &validation) {
            Ok(data) => Ok(data),
            Err(current_err) => {
                // Fallback to previous secret if configured
                if let Some(ref prev_key) = self.previous_decoding_key {
                    if let Ok(data) = decode::<Claims>(token, prev_key, &validation) {
                        return Ok(data);
                    }
                }
                Err(format!("Invalid token: {}", current_err))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_jwt() -> JwtManager {
        JwtManager::new("test-secret-key-for-unit-tests", 900, 604800)
    }

    #[test]
    fn create_token_pair_returns_two_tokens() {
        let jwt = test_jwt();
        let (access, refresh, expiry) = jwt.create_token_pair("user-123", "admin").unwrap();
        assert!(!access.is_empty());
        assert!(!refresh.is_empty());
        assert_ne!(access, refresh);
        assert_eq!(expiry, 900);
    }

    #[test]
    fn validate_access_token_succeeds() {
        let jwt = test_jwt();
        let (access, _, _) = jwt.create_token_pair("user-abc", "member").unwrap();
        let claims = jwt.validate_access_token(&access).unwrap();
        assert_eq!(claims.sub, "user-abc");
        assert_eq!(claims.role, "member");
        assert_eq!(claims.kind, "access");
    }

    #[test]
    fn validate_refresh_token_succeeds() {
        let jwt = test_jwt();
        let (_, refresh, _) = jwt.create_token_pair("user-xyz", "owner").unwrap();
        let claims = jwt.validate_refresh_token(&refresh).unwrap();
        assert_eq!(claims.sub, "user-xyz");
        assert_eq!(claims.role, "owner");
        assert_eq!(claims.kind, "refresh");
    }

    #[test]
    fn access_token_rejected_as_refresh() {
        let jwt = test_jwt();
        let (access, _, _) = jwt.create_token_pair("u1", "admin").unwrap();
        let result = jwt.validate_refresh_token(&access);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Expected refresh token"));
    }

    #[test]
    fn refresh_token_rejected_as_access() {
        let jwt = test_jwt();
        let (_, refresh, _) = jwt.create_token_pair("u1", "admin").unwrap();
        let result = jwt.validate_access_token(&refresh);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Expected access token"));
    }

    #[test]
    fn invalid_token_string_rejected() {
        let jwt = test_jwt();
        let result = jwt.validate_access_token("not.a.valid.jwt");
        assert!(result.is_err());
    }

    #[test]
    fn wrong_secret_rejected() {
        let jwt1 = JwtManager::new("secret-one", 900, 604800);
        let jwt2 = JwtManager::new("secret-two", 900, 604800);
        let (access, _, _) = jwt1.create_token_pair("u1", "admin").unwrap();
        let result = jwt2.validate_access_token(&access);
        assert!(result.is_err());
    }

    #[test]
    fn previous_secret_rotation_accepted() {
        let old = JwtManager::new("old-secret", 900, 604800);
        let new = JwtManager::new("new-secret", 900, 604800).with_previous_secret("old-secret");

        // Token signed with old secret
        let (access, _, _) = old.create_token_pair("u1", "admin").unwrap();

        // New manager with rotation should accept it
        let claims = new.validate_access_token(&access).unwrap();
        assert_eq!(claims.sub, "u1");
    }

    #[test]
    fn expired_token_rejected() {
        let jwt = JwtManager::new("secret", 900, 604800);
        // Manually encode a token with exp set 2 minutes in the past
        // (well beyond jsonwebtoken's default 60s leeway)
        let now = Utc::now().timestamp() as usize;
        let claims = Claims {
            sub: "u1".to_string(),
            role: "admin".to_string(),
            exp: now - 120, // 2 minutes ago
            iat: now - 120,
            kind: "access".to_string(),
        };
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(b"secret"),
        )
        .unwrap();
        let result = jwt.validate_access_token(&token);
        assert!(result.is_err());
    }

    #[test]
    fn claims_contain_iat() {
        let jwt = test_jwt();
        let (access, _, _) = jwt.create_token_pair("u1", "admin").unwrap();
        let claims = jwt.validate_access_token(&access).unwrap();
        assert!(claims.iat > 0);
        assert!(claims.exp > claims.iat);
    }

    #[test]
    fn empty_previous_secret_ignored() {
        let jwt = JwtManager::new("secret", 900, 604800).with_previous_secret("");
        let (access, _, _) = jwt.create_token_pair("u1", "admin").unwrap();
        let claims = jwt.validate_access_token(&access).unwrap();
        assert_eq!(claims.sub, "u1");
    }
}
