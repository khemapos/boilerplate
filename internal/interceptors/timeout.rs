use std::task::{Context, Poll};
use std::time::Duration;

use http::{Request, Response};
use tonic::body::BoxBody;
use tower::{Layer, Service};

// ─── Layer ──────────────────────────────────────────────────────────

/// Tower [`Layer`] that enforces a maximum request duration.
/// Requests exceeding the timeout are cancelled and return `gRPC DEADLINE_EXCEEDED`.
#[derive(Clone)]
pub struct TimeoutLayer {
    timeout: Duration,
}

impl TimeoutLayer {
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl<S> Layer<S> for TimeoutLayer {
    type Service = TimeoutService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        TimeoutService {
            inner,
            timeout: self.timeout,
        }
    }
}

// ─── Service ────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct TimeoutService<S> {
    inner: S,
    timeout: Duration,
}

impl<S, ReqBody> Service<Request<ReqBody>> for TimeoutService<S>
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
        let method = req.uri().path().to_string();
        let timeout = self.timeout;
        let mut svc = self.inner.clone();

        Box::pin(async move {
            match tokio::time::timeout(timeout, svc.call(req)).await {
                Ok(result) => result,
                Err(_elapsed) => {
                    tracing::warn!(
                        method = %method,
                        timeout_ms = timeout.as_millis() as u64,
                        "Request timed out"
                    );

                    // Build gRPC DEADLINE_EXCEEDED response
                    let response = Response::builder()
                        .status(200)
                        .header("content-type", "application/grpc")
                        .header("grpc-status", "4") // DEADLINE_EXCEEDED
                        .header(
                            "grpc-message",
                            format!("request timed out after {}ms", timeout.as_millis()),
                        )
                        .body(tonic::body::empty_body())
                        .unwrap();

                    Ok(response)
                }
            }
        })
    }
}
