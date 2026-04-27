use std::task::{Context, Poll};
use std::time::Instant;

use http::{Request, Response};
use tonic::body::BoxBody;
use tower::{Layer, Service};

// ── ANSI Colors ────────────────────────────────────────────────────
const GREEN_BG: &str = "\x1b[42m\x1b[37m\x1b[1m";
const RED_BG: &str = "\x1b[41m\x1b[37m\x1b[1m";
const YELLOW_BG: &str = "\x1b[43m\x1b[30m\x1b[1m";
const RESET: &str = "\x1b[0m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const RED: &str = "\x1b[31m";
const PURPLE: &str = "\x1b[35m";
const DIM: &str = "\x1b[2m";

// ─── Layer ──────────────────────────────────────────────────────────

/// Tower [`Layer`] that logs every gRPC request with Gin-style coloring:
///
/// ```text
///  OK   gRPC    1.2ms  /auth.AuthService/Login  [a1b2c3d4]
/// ```
#[derive(Clone)]
pub struct LoggingLayer {
    is_dev: bool,
}

impl LoggingLayer {
    pub fn new() -> Self {
        let is_dev = std::env::var("ENVIRONMENT").unwrap_or_default() != "production";
        Self { is_dev }
    }
}

impl<S> Layer<S> for LoggingLayer {
    type Service = LoggingService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        LoggingService {
            inner,
            is_dev: self.is_dev,
        }
    }
}

// ─── Service ────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct LoggingService<S> {
    inner: S,
    is_dev: bool,
}

impl<S, ReqBody> Service<Request<ReqBody>> for LoggingService<S>
where
    S: Service<Request<ReqBody>, Response = Response<BoxBody>> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: std::fmt::Display + 'static,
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
        let request_id = req
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_default();

        let start = Instant::now();
        let mut svc = self.inner.clone();
        let is_dev = self.is_dev;

        Box::pin(async move {
            let response = svc.call(req).await;
            let elapsed = start.elapsed();

            if is_dev {
                match &response {
                    Ok(resp) => {
                        let status = grpc_status_from_response(resp);
                        let (code_badge, is_err) = code_badge(&status);
                        let latency = latency_colored(elapsed);
                        let req_tag = if request_id.is_empty() {
                            String::new()
                        } else {
                            let short = if request_id.len() > 8 {
                                &request_id[..8]
                            } else {
                                &request_id
                            };
                            format!("  {PURPLE}[{short}]{RESET}")
                        };

                        let log_line = format!(
                            "{code_badge}  {PURPLE}gRPC{RESET}  {latency}  {method}{req_tag}"
                        );

                        if is_err {
                            tracing::error!("{}", log_line);
                        } else {
                            tracing::info!("{}", log_line);
                        }
                    }
                    Err(e) => {
                        tracing::error!(
                            "{}  {}gRPC{}  {}  {}",
                            format!("{RED_BG} ERR {RESET}"),
                            PURPLE,
                            RESET,
                            latency_colored(elapsed),
                            format!("{method}  {DIM}{e}{RESET}"),
                        );
                    }
                }
            } else {
                // JSON/structured logging in production
                match &response {
                    Ok(resp) => {
                        let status = grpc_status_from_response(resp);
                        let ms = elapsed.as_secs_f64() * 1000.0;
                        tracing::info!(
                            method = %method,
                            status = %status,
                            latency_ms = format!("{:.2}", ms),
                            request_id = %request_id,
                            "gRPC request"
                        );
                    }
                    Err(e) => {
                        let ms = elapsed.as_secs_f64() * 1000.0;
                        tracing::error!(
                            method = %method,
                            status = "ERROR",
                            latency_ms = format!("{:.2}", ms),
                            error = %e,
                            "gRPC request failed"
                        );
                    }
                }
            }

            response
        })
    }
}

// ── Helpers ──────────────────────────────────────────────────────────

fn grpc_status_from_response<B>(resp: &Response<B>) -> String {
    resp.headers()
        .get("grpc-status")
        .and_then(|v| v.to_str().ok())
        .map(|code| match code {
            "0" => "OK",
            "1" => "CANCELLED",
            "2" => "UNKNOWN",
            "3" => "INVALID",
            "4" => "DEADLINE",
            "5" => "NOT_FOUND",
            "6" => "EXISTS",
            "7" => "DENIED",
            "8" => "EXHAUSTED",
            "9" => "PRE_COND",
            "10" => "ABORTED",
            "11" => "OOB",
            "12" => "UNIMPL",
            "13" => "INTERNAL",
            "14" => "UNAVAIL",
            "15" => "DATA_LOSS",
            "16" => "UNAUTH",
            _ => code,
        })
        .unwrap_or("OK")
        .to_string()
}

fn code_badge(status: &str) -> (String, bool) {
    let is_err = status != "OK";
    let bg = if is_err {
        if status == "INVALID" || status == "NOT_FOUND" || status == "UNAUTH" || status == "EXISTS"
        {
            YELLOW_BG
        } else {
            RED_BG
        }
    } else {
        GREEN_BG
    };
    (format!("{bg} {status:<6}{RESET}"), is_err)
}

fn latency_colored(d: std::time::Duration) -> String {
    let ms = d.as_secs_f64() * 1000.0;
    let s = if ms < 1.0 {
        format!("{:.0}µs", d.as_micros())
    } else if ms < 1000.0 {
        format!("{:.1}ms", ms)
    } else {
        format!("{:.2}s", d.as_secs_f64())
    };

    let padded = format!("{:>8}", s);
    if ms < 50.0 {
        format!("{GREEN}{padded}{RESET}")
    } else if ms < 300.0 {
        format!("{YELLOW}{padded}{RESET}")
    } else {
        format!("{RED}{padded}{RESET}")
    }
}
