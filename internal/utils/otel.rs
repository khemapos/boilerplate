//! OpenTelemetry integration for distributed tracing.
//!
//! Enable with `cargo build --features otel`.
//!
//! Set these environment variables:
//! - `OTEL_SERVICE_NAME` (default: "rust-grpc-auth")
//! - `OTEL_EXPORTER_OTLP_ENDPOINT` (e.g. "http://localhost:4317")

#[cfg(feature = "otel")]
use opentelemetry::trace::TracerProvider as _;

/// Initialize OpenTelemetry tracing pipeline.
///
/// Returns a guard that flushes spans on drop.
/// Call this after `logger::init()` but before server start.
///
/// # Example
/// ```ignore
/// let _otel_guard = otel::init();
/// ```
#[cfg(feature = "otel")]
pub fn init() -> OtelGuard {
    use opentelemetry_otlp::WithExportConfig;

    let service_name =
        std::env::var("OTEL_SERVICE_NAME").unwrap_or_else(|_| "rust-grpc-auth".to_string());

    let endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
        .unwrap_or_else(|_| "http://localhost:4317".to_string());

    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(&endpoint)
        .build()
        .expect("Failed to create OTLP exporter");

    let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(
            opentelemetry_sdk::Resource::builder()
                .with_service_name(service_name.clone())
                .build(),
        )
        .build();

    let tracer = provider.tracer(service_name.clone());

    // Wire into tracing-subscriber as a layer
    let otel_layer = tracing_opentelemetry::layer().with_tracer(tracer);

    // Add the OTel layer to the existing tracing subscriber
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    use tracing_subscriber::EnvFilter;

    tracing_subscriber::registry()
        .with(EnvFilter::from_default_env())
        .with(otel_layer)
        .init();

    tracing::info!(
        service = %service_name,
        endpoint = %endpoint,
        "OpenTelemetry tracing initialized"
    );

    OtelGuard { provider }
}

/// Guard that flushes and shuts down the OTel provider on drop.
#[cfg(feature = "otel")]
pub struct OtelGuard {
    provider: opentelemetry_sdk::trace::SdkTracerProvider,
}

#[cfg(feature = "otel")]
impl Drop for OtelGuard {
    fn drop(&mut self) {
        if let Err(e) = self.provider.shutdown() {
            tracing::error!(error = %e, "Failed to shut down OTel provider");
        }
    }
}

/// No-op when `otel` feature is disabled.
#[cfg(not(feature = "otel"))]
pub fn init() -> OtelGuard {
    OtelGuard
}

/// No-op guard.
#[cfg(not(feature = "otel"))]
pub struct OtelGuard;
