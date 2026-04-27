use std::fmt::Write;
use std::sync::Arc;
use std::task::{Context, Poll};

use http::{Request, Response};
use tonic::body::BoxBody;
use tower::{Layer, Service};

use crate::internal::utils::cache_trait::CacheBackend;

// ─── Configuration ──────────────────────────────────────────────

/// Methods with stricter rate limits (auth-critical + privilege escalation).
const STRICT_METHODS: &[&str] = &[
    // ── Auth ────────────────────────────────
    "/auth.AuthService/Login",
    "/auth.AuthService/Register",
    "/auth.AuthService/RegisterWithPhone",
    "/auth.AuthService/ForgotPassword",
    "/auth.AuthService/ResetPassword",
    "/auth.AuthService/Verify2FA",
    "/auth.AuthService/ChangePassword",
    "/auth.AuthService/DeleteAccount",
];

/// Methods exempt from rate limiting.
const EXEMPT_METHODS: &[&str] = &[
    // ── Health / Reflection ────────────────
    "/grpc.health.v1.Health/Check",
    "/grpc.health.v1.Health/Watch",
    "/grpc.reflection.v1alpha.ServerReflection/ServerReflectionInfo",
    "/grpc.reflection.v1.ServerReflection/ServerReflectionInfo",
    "/auth.AuthService/GetHealth",
];

/// IP-level limits
const IP_DEFAULT_LIMIT: u32 = 300;
const IP_STRICT_LIMIT: u32 = 30;

/// User-level limits (higher since it's per-authenticated-user)
const USER_DEFAULT_LIMIT: u32 = 600;
const USER_STRICT_LIMIT: u32 = 60;

/// Window duration in seconds.
const WINDOW_SECS: u64 = 60;

// ─── Layer ──────────────────────────────────────────────────────

/// Tower [`Layer`] that applies per-IP and per-user rate limiting.
#[derive(Clone)]
pub struct RateLimitLayer {
    cache: Arc<dyn CacheBackend>,
}

impl RateLimitLayer {
    pub fn new(cache: Arc<dyn CacheBackend>) -> Self {
        Self { cache }
    }
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitService {
            inner,
            cache: self.cache.clone(),
        }
    }
}

// ─── Service ────────────────────────────────────────────────────

#[derive(Clone)]
pub struct RateLimitService<S> {
    inner: S,
    cache: Arc<dyn CacheBackend>,
}

impl<S, ReqBody> Service<Request<ReqBody>> for RateLimitService<S>
where
    S: Service<Request<ReqBody>, Response = Response<BoxBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    ReqBody: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<ReqBody>) -> Self::Future {
        let path = req.uri().path().to_string();

        // Skip exempt methods
        if EXEMPT_METHODS.iter().any(|m| path == *m) {
            let mut svc = self.inner.clone();
            return Box::pin(async move { svc.call(req).await });
        }

        let is_strict = STRICT_METHODS.iter().any(|m| path == *m);

        // Extract IP from x-forwarded-for or peer address
        let ip = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Extract user_id if authenticated (set by auth interceptor)
        let user_id = req
            .headers()
            .get("x-user-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let cache = self.cache.clone();
        let mut svc = self.inner.clone();

        Box::pin(async move {
            let window = std::time::Duration::from_secs(WINDOW_SECS);

            // ── Per-IP rate limit ────────────────────────────────
            let ip_limit = if is_strict {
                IP_STRICT_LIMIT
            } else {
                IP_DEFAULT_LIMIT
            };
            let mut ip_key = String::with_capacity(48 + ip.len() + path.len());
            let _ = write!(ip_key, "rate:ip:{}:{}", ip, path);
            let ip_count = cache.increment(&ip_key, window).await;

            if ip_count > ip_limit {
                tracing::warn!(ip = %ip, method = %path, count = ip_count, limit = ip_limit, "IP rate limit exceeded");
                let status = tonic::Status::resource_exhausted(
                    "Rate limit exceeded. Please try again later.",
                );
                return Ok(status.into_http());
            }

            // ── Per-user rate limit (authenticated requests only)
            if let Some(ref uid) = user_id {
                let user_limit = if is_strict {
                    USER_STRICT_LIMIT
                } else {
                    USER_DEFAULT_LIMIT
                };
                let mut user_key = String::with_capacity(48 + uid.len() + path.len());
                let _ = write!(user_key, "rate:user:{}:{}", uid, path);
                let user_count = cache.increment(&user_key, window).await;

                if user_count > user_limit {
                    tracing::warn!(user_id = %uid, method = %path, count = user_count, limit = user_limit, "User rate limit exceeded");
                    let status = tonic::Status::resource_exhausted(
                        "Rate limit exceeded. Please try again later.",
                    );
                    return Ok(status.into_http());
                }
            }

            svc.call(req).await
        })
    }
}
