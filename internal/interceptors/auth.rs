use std::sync::Arc;

use sha2::{Digest, Sha256};
use tonic::{service::Interceptor, Request, Status};

use crate::internal::utils::cache_trait::CacheBackend;
use crate::internal::utils::jwt::JwtManager;

/// Metadata key for the authenticated user ID, set by the interceptor.
pub const USER_ID_KEY: &str = "x-user-id";
/// Metadata key for the authenticated user role.
pub const USER_ROLE_KEY: &str = "x-user-role";

/// Tonic interceptor that validates the `authorization` metadata header.
///
/// If the token is valid, it injects `x-user-id` and `x-user-role` into
/// the request metadata so downstream services can read them.
///
/// Checks for blacklisted tokens (logged-out tokens still within their expiry).
#[derive(Clone)]
pub struct AuthInterceptor {
    jwt: Arc<JwtManager>,
    cache: Arc<dyn CacheBackend>,
}

impl AuthInterceptor {
    pub fn new(jwt: Arc<JwtManager>, cache: Arc<dyn CacheBackend>) -> Self {
        Self { jwt, cache }
    }

    fn hash_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Bridge from sync interceptor context to async cache.
    /// This is safe because the interceptor runs within a tokio runtime.
    fn cache_get_sync(&self, key: &str) -> Option<String> {
        let cache = self.cache.clone();
        let key = key.to_string();
        tokio::task::block_in_place(|| tokio::runtime::Handle::current().block_on(cache.get(&key)))
    }

    fn cache_exists_sync(&self, key: &str) -> bool {
        let cache = self.cache.clone();
        let key = key.to_string();
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(cache.exists(&key))
        })
    }
}

impl Interceptor for AuthInterceptor {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        let token = match request.metadata().get("authorization") {
            Some(value) => {
                let value = value
                    .to_str()
                    .map_err(|_| Status::unauthenticated("Invalid authorization header"))?;
                value.strip_prefix("Bearer ").unwrap_or(value).to_string()
            }
            None => return Ok(request),
        };

        // Check if this token has been blacklisted (logged out)
        let blacklist_key = format!("blacklist:{}", Self::hash_token(&token));
        if self.cache_exists_sync(&blacklist_key) {
            return Err(Status::unauthenticated("Token has been revoked"));
        }

        match self.jwt.validate_access_token(&token) {
            Ok(claims) => {
                // Check if all tokens for this user have been blacklisted (e.g. password change)
                // The cache stores the Unix timestamp when the blacklist was set.
                // Only tokens issued BEFORE that time are rejected.
                let user_blacklist_key = format!("blacklist_user:{}", claims.sub);
                if let Some(ts_str) = self.cache_get_sync(&user_blacklist_key) {
                    if let Ok(blacklist_ts) = ts_str.parse::<usize>() {
                        if claims.iat < blacklist_ts {
                            return Err(Status::unauthenticated("Token has been revoked"));
                        }
                    } else {
                        // Legacy format (value is "1") — reject all tokens
                        return Err(Status::unauthenticated("Token has been revoked"));
                    }
                }

                request.metadata_mut().insert(
                    USER_ID_KEY,
                    claims
                        .sub
                        .parse()
                        .map_err(|_| Status::internal("Failed to set user id"))?,
                );
                request.metadata_mut().insert(
                    USER_ROLE_KEY,
                    claims
                        .role
                        .parse()
                        .map_err(|_| Status::internal("Failed to set user role"))?,
                );
                Ok(request)
            }
            Err(e) => Err(Status::unauthenticated(format!("Invalid token: {}", e))),
        }
    }
}

/// Extract the authenticated user ID from request metadata.
#[allow(clippy::result_large_err)]
pub fn require_auth<T>(request: &Request<T>) -> Result<(String, String), Status> {
    let user_id = request
        .metadata()
        .get(USER_ID_KEY)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string())
        .ok_or_else(|| Status::unauthenticated("Authentication required"))?;

    let role = request
        .metadata()
        .get(USER_ROLE_KEY)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string())
        .unwrap_or_else(|| "user".to_string());

    Ok((user_id, role))
}

/// Require the caller to have admin role.
#[allow(clippy::result_large_err)]
pub fn require_admin<T>(request: &Request<T>) -> Result<(String, String), Status> {
    let (user_id, role) = require_auth(request)?;
    if role != "admin" && role != "super_admin" {
        return Err(Status::permission_denied("Admin access required"));
    }
    Ok((user_id, role))
}
