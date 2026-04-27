use std::task::{Context, Poll};

use http::{HeaderValue, Request, Response};
use tonic::body::BoxBody;
use tower::{Layer, Service};
use uuid::Uuid;

/// Metadata key for the request ID, injected by the RequestIdLayer.
pub const REQUEST_ID_KEY: &str = "x-request-id";

// ─── Layer ──────────────────────────────────────────────────────

/// Tower [`Layer`] that assigns a unique request ID (UUID v4) to every
/// incoming gRPC request and attaches it to the `tracing` span.
#[derive(Clone)]
pub struct RequestIdLayer;

impl<S> Layer<S> for RequestIdLayer {
    type Service = RequestIdService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RequestIdService { inner }
    }
}

// ─── Service ────────────────────────────────────────────────────

#[derive(Clone)]
pub struct RequestIdService<S> {
    inner: S,
}

impl<S, ReqBody> Service<Request<ReqBody>> for RequestIdService<S>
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

    fn call(&mut self, mut req: Request<ReqBody>) -> Self::Future {
        // Reuse client-provided request ID or generate a new one.
        let request_id = req
            .headers()
            .get(REQUEST_ID_KEY)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        // Inject into request headers so downstream services can read it.
        if let Ok(val) = HeaderValue::from_str(&request_id) {
            req.headers_mut().insert(REQUEST_ID_KEY, val);
        }

        let span = tracing::info_span!(
            "grpc",
            request_id = %request_id,
            method = %req.uri().path(),
        );

        let mut svc = self.inner.clone();
        Box::pin(async move {
            let _guard = span.enter();
            let mut response = svc.call(req).await?;

            // Echo the request ID back in the response headers.
            if let Ok(val) = HeaderValue::from_str(&request_id) {
                response.headers_mut().insert(REQUEST_ID_KEY, val);
            }

            Ok(response)
        })
    }
}
