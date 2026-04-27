use std::task::{Context, Poll};

use http::{Request, Response};
use tonic::body::BoxBody;
use tower::{Layer, Service};

// ─── Layer ──────────────────────────────────────────────────────────

/// Tower [`Layer`] that catches panics in downstream services and returns
/// `gRPC INTERNAL` instead of crashing the server.
///
/// In Rust, panics across async tasks can abort the entire runtime.
/// This layer uses `std::panic::catch_unwind` via `tokio::task::spawn`
/// to safely recover.
#[derive(Clone)]
pub struct RecoveryLayer;

impl<S> Layer<S> for RecoveryLayer {
    type Service = RecoveryService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RecoveryService { inner }
    }
}

// ─── Service ────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct RecoveryService<S> {
    inner: S,
}

impl<S, ReqBody> Service<Request<ReqBody>> for RecoveryService<S>
where
    S: Service<Request<ReqBody>, Response = Response<BoxBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Into<Box<dyn std::error::Error + Send + Sync>> + Send + 'static,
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
        let mut svc = self.inner.clone();

        Box::pin(async move {
            // AssertUnwindSafe is required because the future may not be UnwindSafe.
            // We log the panic info and return a proper gRPC response instead of aborting.
            let result = tokio::task::spawn(async move { svc.call(req).await }).await;

            match result {
                Ok(service_result) => service_result,
                Err(join_err) => {
                    // JoinError means the spawned task panicked
                    let panic_info = if join_err.is_panic() {
                        let payload = join_err.into_panic();
                        if let Some(s) = payload.downcast_ref::<&str>() {
                            s.to_string()
                        } else if let Some(s) = payload.downcast_ref::<String>() {
                            s.clone()
                        } else {
                            "unknown panic".to_string()
                        }
                    } else {
                        "task cancelled".to_string()
                    };

                    tracing::error!(
                        method = %method,
                        panic = %panic_info,
                        "🔥 PANIC recovered in gRPC handler"
                    );

                    // Build an HTTP response that maps to gRPC INTERNAL
                    let response = Response::builder()
                        .status(200) // gRPC always uses 200 at HTTP level
                        .header("content-type", "application/grpc")
                        .header("grpc-status", "13") // INTERNAL
                        .header("grpc-message", "internal server error")
                        .body(tonic::body::empty_body())
                        .unwrap();

                    Ok(response)
                }
            }
        })
    }
}
