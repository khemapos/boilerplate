pub mod cron_jobs;
pub mod events;
pub mod http_server;
pub mod proto;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use ::http::header::HeaderName;
use tokio::signal;
use tonic::transport::Server;
use tonic_reflection::server::Builder as ReflectionBuilder;
use tonic_web::GrpcWebLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::info;

use crate::internal::interceptors::auth::AuthInterceptor;
use crate::internal::interceptors::logging::LoggingLayer;
use crate::internal::interceptors::metrics::{GrpcMetrics, MetricsLayer};
use crate::internal::interceptors::rate_limit::RateLimitLayer;
use crate::internal::interceptors::recovery::RecoveryLayer;
use crate::internal::interceptors::request_id::RequestIdLayer;
use crate::internal::interceptors::timeout::TimeoutLayer;
use crate::internal::modules::auth::auth_service::AuthServiceImpl;
use crate::internal::utils::alerts::AlertHelper;
use crate::internal::utils::broadcaster::NotificationBroadcaster;
use crate::internal::utils::cache::MemoryCache;
use crate::internal::utils::cache_trait::CacheBackend;
use crate::internal::utils::email::EmailService;
use crate::internal::utils::eventbus::EventBus;
use crate::internal::utils::featureflags::FeatureFlagManager;
use crate::internal::utils::google::GoogleAuth;
use crate::internal::utils::jwt::JwtManager;
use crate::internal::utils::notifier::ResilientNotifier;
use crate::internal::utils::shutdown::ShutdownCoordinator;
use crate::internal::utils::sms::SmsService;
use crate::internal::utils::telegram::TelegramService;

use proto::proto_auth::auth_service_server::AuthServiceServer;

/// Entry point: initialize all subsystems and start the gRPC server.
pub async fn run() {
    // ── Env & Logging ────────────────────────────────────────────
    dotenvy::dotenv().expect("Failed to load .env file");

    let environment = std::env::var("ENVIRONMENT").unwrap_or_else(|_| "development".into());
    crate::internal::utils::logger::init("auth", &environment);

    // OpenTelemetry distributed tracing (no-op unless `--features otel`)
    let _otel_guard = crate::internal::utils::otel::init();

    // ── Startup Banner ──────────────────────────────────────────
    let port = std::env::var("GRPC_PORT").unwrap_or_else(|_| "50050".into());
    let metrics_port: u16 = std::env::var("METRICS_PORT")
        .unwrap_or_else(|_| "9090".into())
        .parse()
        .unwrap_or(9090);
    let ws_port: u16 = std::env::var("WS_PORT")
        .unwrap_or_else(|_| "9091".into())
        .parse()
        .unwrap_or(9091);
    crate::internal::utils::logger::log_startup("auth", &port, &environment, metrics_port, ws_port);

    // ── Config ───────────────────────────────────────────────────
    let config = crate::internal::config::AppConfig::from_env();

    // ── Database ─────────────────────────────────────────────────
    let database = crate::internal::config::init_db(&config).await;

    // ── Shared Services ─────────────────────────────────────────
    let jwt_previous_secret = std::env::var("JWT_SECRET_PREVIOUS").unwrap_or_default();
    let jwt = Arc::new(
        JwtManager::new(
            &config.jwt_secret,
            config.jwt_access_expiry_secs,
            config.jwt_refresh_expiry_secs,
        )
        .with_previous_secret(&jwt_previous_secret),
    );

    // ── Cache Backend ────────────────────────────────────────────
    let cache: Arc<dyn CacheBackend> = {
        #[cfg(feature = "redis")]
        if let Some(ref redis_url) = config.redis_url {
            match crate::internal::utils::redis_cache::redis_cache::RedisCache::new(redis_url).await
            {
                Ok(rc) => Arc::new(rc),
                Err(e) => {
                    tracing::error!(error = %e, "Failed to connect to Redis, falling back to in-memory cache");
                    let mem = Arc::new(MemoryCache::new());
                    crate::internal::utils::cache::spawn_cleanup_task(mem.clone(), 300);
                    mem
                }
            }
        } else {
            let mem = Arc::new(MemoryCache::new());
            crate::internal::utils::cache::spawn_cleanup_task(mem.clone(), 300);
            mem
        }

        #[cfg(not(feature = "redis"))]
        {
            let mem = Arc::new(MemoryCache::new());
            crate::internal::utils::cache::spawn_cleanup_task(mem.clone(), 300);
            mem
        }
    };

    let email = Arc::new(EmailService::new(
        &config.resend_api_key,
        &config.email_from,
        &config.email_from_name,
        &config.frontend_url,
    ));

    let sms = Arc::new(SmsService::new(
        &config.plasgate_private_key,
        &config.plasgate_secret_key,
        &config.plasgate_sender,
    ));

    let telegram = Arc::new(TelegramService::new(
        &config.telegram_gateway_token,
        &config.telegram_bot_token,
    ));

    let google = Arc::new(GoogleAuth::new(&config.google_client_id));

    // ── Resilient Notifier (circuit breaker + retry) ─────────────
    let notifier = Arc::new(ResilientNotifier::new(
        email.clone(),
        sms.clone(),
        telegram.clone(),
    ));

    // ── Event Bus ────────────────────────────────────────────────
    let event_bus = EventBus::new();

    // ── Notification Broadcaster ─────────────────────────────────
    #[cfg(feature = "redis")]
    let broadcaster = {
        if let Some(ref redis_url) = config.redis_url {
            match NotificationBroadcaster::with_redis(256, redis_url).await {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!(error = %e, "Redis broadcaster failed, falling back to in-memory");
                    NotificationBroadcaster::new(256)
                }
            }
        } else {
            NotificationBroadcaster::new(256)
        }
    };
    #[cfg(not(feature = "redis"))]
    let broadcaster = NotificationBroadcaster::new(256);

    // ── Webhook Manager ──────────────────────────────────────────
    let webhook_mgr = Arc::new(crate::internal::utils::webhook::WebhookManager::new(
        &database,
    ));

    // ── Register Event Handlers ──────────────────────────────────
    events::register_all(&event_bus, &database, &broadcaster, &webhook_mgr).await;

    // ── Feature Flags ───────────────────────────────────────────
    let feature_flags = FeatureFlagManager::new(&database);
    feature_flags.spawn_refresh(60);
    info!("Feature flags loaded (refresh every 60s)");

    // ── Admin Alerts (Telegram) ───────────────────────────────
    let alerts = Arc::new(AlertHelper::new(notifier.clone(), &config.alert_chat_id));
    if alerts.is_configured() {
        info!("Telegram admin alerts enabled");
    }

    // ── Metrics ─────────────────────────────────────────────────
    let mut grpc_metrics = GrpcMetrics::new();
    grpc_metrics.set_pool(database.clone());
    let metrics = Arc::new(grpc_metrics);

    // ── Cron Scheduler ─────────────────────────────────────────
    let mut cron =
        cron_jobs::register_and_start(&database, &event_bus, &broadcaster, Some(&metrics.registry));

    let start_time = Instant::now();

    // ── gRPC Services ────────────────────────────────────────────
    let auth_service = AuthServiceImpl::new(
        &database,
        jwt.clone(),
        cache.clone(),
        email,
        sms,
        telegram,
        google,
        notifier,
        event_bus.clone(),
        start_time,
    );

    let interceptor = AuthInterceptor::new(jwt.clone(), cache.clone());

    let reflection = ReflectionBuilder::configure()
        .register_encoded_file_descriptor_set(proto::FILE_DESCRIPTOR_SET)
        .register_encoded_file_descriptor_set(tonic_health::pb::FILE_DESCRIPTOR_SET)
        .build_v1()
        .expect("Failed to build gRPC reflection service");

    // ── Standard gRPC Health Check ──────────────────────────────
    let (mut health_reporter, health_service) = tonic_health::server::health_reporter();
    health_reporter
        .set_serving::<AuthServiceServer<AuthServiceImpl>>()
        .await;

    // ── CORS ─────────────────────────────────────────────────────
    let allowed_origins: Vec<::http::HeaderValue> = config
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_headers([
            ::http::header::CONTENT_TYPE,
            ::http::header::AUTHORIZATION,
            HeaderName::from_static("x-grpc-web"),
            HeaderName::from_static("grpc-timeout"),
            HeaderName::from_static("x-user-agent"),
            HeaderName::from_static("x-request-id"),
        ])
        .allow_methods([
            ::http::Method::GET,
            ::http::Method::POST,
            ::http::Method::OPTIONS,
        ])
        .expose_headers([
            HeaderName::from_static("grpc-status"),
            HeaderName::from_static("grpc-message"),
            HeaderName::from_static("x-request-id"),
        ]);

    // ── Side-channel HTTP + WS Servers ───────────────────────────
    let side_channel = http_server::spawn(
        metrics.clone(),
        config.metrics_port,
        config.ws_port,
        broadcaster.clone(),
        jwt.clone(),
        database.clone(),
    );

    // ── TLS ──────────────────────────────────────────────────────
    let addr: SocketAddr = format!("{}:{}", config.grpc_host, config.grpc_port)
        .parse()
        .expect("Invalid GRPC_HOST:GRPC_PORT address");

    let use_tls = config.tls_cert_path.is_some() && config.tls_key_path.is_some();

    let builder = if use_tls {
        let cert_path = config.tls_cert_path.as_ref().unwrap();
        let key_path = config.tls_key_path.as_ref().unwrap();
        let cert = std::fs::read_to_string(cert_path)
            .unwrap_or_else(|e| panic!("Failed to read TLS cert {}: {}", cert_path, e));
        let key = std::fs::read_to_string(key_path)
            .unwrap_or_else(|e| panic!("Failed to read TLS key {}: {}", key_path, e));

        let tls_config = tonic::transport::ServerTlsConfig::new()
            .identity(tonic::transport::Identity::from_pem(cert, key));

        Server::builder()
            .tls_config(tls_config)
            .expect("Invalid TLS configuration")
    } else {
        Server::builder()
    };

    // ── Bind with SO_REUSEADDR so ports free immediately on exit ─
    let grpc_listener = {
        let socket = socket2::Socket::new(
            socket2::Domain::for_address(addr),
            socket2::Type::STREAM,
            Some(socket2::Protocol::TCP),
        )
        .expect("Failed to create gRPC socket");
        socket.set_reuse_address(true).ok();
        #[cfg(not(windows))]
        socket.set_reuse_port(true).ok();
        socket.set_nonblocking(true).ok();
        socket
            .bind(&addr.into())
            .unwrap_or_else(|e| panic!("Failed to bind gRPC on {}: {}", addr, e));
        socket.listen(1024).expect("Failed to listen on gRPC socket");
        let std_listener: std::net::TcpListener = socket.into();
        tokio::net::TcpListener::from_std(std_listener)
            .expect("Failed to create tokio TcpListener from std")
    };
    let incoming = tokio_stream::wrappers::TcpListenerStream::new(grpc_listener);

    // ── Startup Alert ───────────────────────────────────────────
    alerts.startup(&config.grpc_port.to_string(), env!("CARGO_PKG_VERSION"));
    crate::internal::utils::logger::log_ready("auth", &config.grpc_port.to_string());

    // ── Serve ────────────────────────────────────────────────────
    builder
        .accept_http1(true)
        .layer(cors)
        .layer(GrpcWebLayer::new())
        .layer(RecoveryLayer)
        .layer(TimeoutLayer::new(std::time::Duration::from_secs(30)))
        .layer(LoggingLayer::new())
        .layer(RequestIdLayer)
        .layer(MetricsLayer::new(metrics.clone()))
        .layer(RateLimitLayer::new(cache.clone()))
        .add_service(reflection)
        .add_service(health_service)
        .add_service(tonic::service::interceptor::InterceptedService::new(
            AuthServiceServer::new(auth_service)
                .max_decoding_message_size(4 * 1024 * 1024) // 4 MB
                .max_encoding_message_size(4 * 1024 * 1024),
            interceptor,
        ))
        .serve_with_incoming_shutdown(incoming, shutdown_signal())
        .await
        .expect("gRPC server failed");

    // ── Graceful Shutdown ───────────────────────────────────────
    crate::internal::utils::logger::log_shutdown();

    // Force-quit on second Ctrl+C during shutdown
    tokio::spawn(async {
        signal::ctrl_c().await.ok();
        info!("Received second Ctrl+C, forcing exit");
        std::process::exit(0);
    });

    let mut shutdown = ShutdownCoordinator::new();

    shutdown.register(
        "side-channels",
        std::time::Duration::from_secs(2),
        move || async move {
            side_channel.shutdown();
            Ok(())
        },
    );

    shutdown.register(
        "cron-scheduler",
        std::time::Duration::from_secs(5),
        move || async move {
            cron.stop().await;
            Ok(())
        },
    );

    shutdown.register(
        "grpc-health",
        std::time::Duration::from_secs(2),
        move || async move {
            health_reporter
                .set_not_serving::<AuthServiceServer<AuthServiceImpl>>()
                .await;
            Ok(())
        },
    );

    let alerts_clone = alerts.clone();
    shutdown.register(
        "alerts",
        std::time::Duration::from_secs(10),
        move || async move {
            alerts_clone.shutdown().await;
            Ok(())
        },
    );

    shutdown.register(
        "broadcaster",
        std::time::Duration::from_secs(2),
        move || async move {
            broadcaster.shutdown().await;
            Ok(())
        },
    );

    let _ = shutdown.shutdown().await;
}

/// Wait for SIGINT (Ctrl+C) or SIGTERM, then return to trigger graceful shutdown.
async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => info!("Received SIGINT, shutting down..."),
        _ = terminate => info!("Received SIGTERM, shutting down..."),
    }
}
