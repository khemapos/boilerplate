use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use http::{Request, Response};
use prometheus::{
    Encoder, HistogramOpts, HistogramVec, IntCounterVec, IntGauge, Opts, Registry, TextEncoder,
};
use sqlx::PgPool;
use tonic::body::BoxBody;
use tower::{Layer, Service};

// ─── Metrics Registry ───────────────────────────────────────────

/// Shared Prometheus metrics for the gRPC server.
#[derive(Clone)]
pub struct GrpcMetrics {
    pub registry: Registry,
    pub requests_total: IntCounterVec,
    pub request_duration: HistogramVec,
    pub requests_in_flight: IntGauge,
    // DB pool gauges — updated at scrape time
    db_pool_active: IntGauge,
    db_pool_idle: IntGauge,
    db_pool_size: IntGauge,
    db_pool: Option<PgPool>,
}

impl GrpcMetrics {
    pub fn new() -> Self {
        let registry = Registry::new();

        let requests_total = IntCounterVec::new(
            Opts::new("grpc_requests_total", "Total gRPC requests"),
            &["method", "status"],
        )
        .unwrap();

        let request_duration = HistogramVec::new(
            HistogramOpts::new(
                "grpc_request_duration_seconds",
                "gRPC request duration in seconds",
            )
            .buckets(vec![
                0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0,
            ]),
            &["method"],
        )
        .unwrap();

        let requests_in_flight = IntGauge::new(
            "grpc_requests_in_flight",
            "Number of gRPC requests currently being processed",
        )
        .unwrap();

        let db_pool_active = IntGauge::new(
            "sqlx_pool_connections_active",
            "Active (in-use) database connections",
        )
        .unwrap();

        let db_pool_idle = IntGauge::new(
            "sqlx_pool_connections_idle",
            "Idle database connections in pool",
        )
        .unwrap();

        let db_pool_size = IntGauge::new(
            "sqlx_pool_connections_total",
            "Total database connections (active + idle)",
        )
        .unwrap();

        registry.register(Box::new(requests_total.clone())).unwrap();
        registry
            .register(Box::new(request_duration.clone()))
            .unwrap();
        registry
            .register(Box::new(requests_in_flight.clone()))
            .unwrap();
        registry.register(Box::new(db_pool_active.clone())).unwrap();
        registry.register(Box::new(db_pool_idle.clone())).unwrap();
        registry.register(Box::new(db_pool_size.clone())).unwrap();

        Self {
            registry,
            requests_total,
            request_duration,
            requests_in_flight,
            db_pool_active,
            db_pool_idle,
            db_pool_size,
            db_pool: None,
        }
    }

    /// Set the database pool for pool metrics collection.
    pub fn set_pool(&mut self, pool: PgPool) {
        self.db_pool = Some(pool);
    }

    /// Encode all metrics as Prometheus text format.
    pub fn encode(&self) -> String {
        // Update pool gauges at scrape time
        if let Some(ref pool) = self.db_pool {
            let idle = pool.num_idle() as i64;
            let size = pool.size() as i64;
            self.db_pool_idle.set(idle);
            self.db_pool_size.set(size);
            self.db_pool_active.set(size - idle);
        }

        let mut buffer = Vec::new();
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        encoder.encode(&metric_families, &mut buffer).unwrap();
        String::from_utf8(buffer).unwrap()
    }
}

// ─── Layer ──────────────────────────────────────────────────────

#[derive(Clone)]
pub struct MetricsLayer {
    metrics: Arc<GrpcMetrics>,
}

impl MetricsLayer {
    pub fn new(metrics: Arc<GrpcMetrics>) -> Self {
        Self { metrics }
    }
}

impl<S> Layer<S> for MetricsLayer {
    type Service = MetricsService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        MetricsService {
            inner,
            metrics: self.metrics.clone(),
        }
    }
}

// ─── Service ────────────────────────────────────────────────────

#[derive(Clone)]
pub struct MetricsService<S> {
    inner: S,
    metrics: Arc<GrpcMetrics>,
}

impl<S, ReqBody> Service<Request<ReqBody>> for MetricsService<S>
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
        let metrics = self.metrics.clone();
        let start = Instant::now();

        metrics.requests_in_flight.inc();

        let mut svc = self.inner.clone();
        Box::pin(async move {
            let result = svc.call(req).await;

            metrics.requests_in_flight.dec();

            let status = match &result {
                Ok(resp) => {
                    // Extract gRPC status from headers
                    resp.headers()
                        .get("grpc-status")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("0")
                        .to_string()
                }
                Err(_) => "error".to_string(),
            };

            let elapsed = start.elapsed().as_secs_f64();
            metrics
                .requests_total
                .with_label_values(&[&method, &status])
                .inc();
            metrics
                .request_duration
                .with_label_values(&[&method])
                .observe(elapsed);

            result
        })
    }
}
