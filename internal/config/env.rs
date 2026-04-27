use std::env;

/// Application configuration loaded entirely from environment variables.
/// Panics if any required variable is missing — no defaults.
pub struct AppConfig {
    // Server
    pub database_url: String,
    pub grpc_host: String,
    pub grpc_port: u16,

    // JWT
    pub jwt_secret: String,
    pub jwt_access_expiry_secs: u64,
    pub jwt_refresh_expiry_secs: u64,

    // Resend (email)
    pub resend_api_key: String,
    pub email_from: String,
    pub email_from_name: String,
    pub frontend_url: String,

    // Plasgate (SMS)
    pub plasgate_private_key: String,
    pub plasgate_secret_key: String,
    pub plasgate_sender: String,

    // Telegram
    pub telegram_bot_token: String,
    pub telegram_gateway_token: String,

    // Google OAuth
    pub google_client_id: String,

    // CORS
    pub cors_origins: Vec<String>,

    // Redis (optional — enables shared cache for multi-instance)
    #[cfg_attr(not(feature = "redis"), allow(dead_code))]
    pub redis_url: Option<String>,

    // TLS (optional)
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,

    // OpenTelemetry (optional — build with --features otel)
    #[allow(dead_code)]
    pub otel_service_name: String,

    // Prometheus metrics
    pub metrics_port: u16,

    // WebSocket notifications (defaults to metrics_port + 1)
    pub ws_port: u16,

    // Telegram admin alerts (optional — set ALERT_CHAT_ID for notifications)
    pub alert_chat_id: String,
}

impl AppConfig {
    /// Load configuration from environment variables.
    ///
    /// # Panics
    /// Panics with a descriptive message if any required env var is missing or invalid.
    pub fn from_env() -> Self {
        Self {
            database_url: required_var("DATABASE_URL"),
            grpc_host: required_var("GRPC_HOST"),
            grpc_port: required_var("GRPC_PORT")
                .parse::<u16>()
                .expect("GRPC_PORT must be a valid u16"),
            jwt_secret: required_var("JWT_SECRET"),
            jwt_access_expiry_secs: required_var("JWT_ACCESS_EXPIRY_SECS")
                .parse::<u64>()
                .expect("JWT_ACCESS_EXPIRY_SECS must be a valid u64"),
            jwt_refresh_expiry_secs: required_var("JWT_REFRESH_EXPIRY_SECS")
                .parse::<u64>()
                .expect("JWT_REFRESH_EXPIRY_SECS must be a valid u64"),
            resend_api_key: optional_var("RESEND_API_KEY"),
            email_from: optional_var_or("EMAIL_FROM", "onboarding@resend.dev"),
            email_from_name: optional_var_or("EMAIL_FROM_NAME", "Base"),
            frontend_url: optional_var_or("FRONTEND_URL", "http://localhost:5173"),
            plasgate_private_key: optional_var("PLASGATE_PRIVATE_KEY"),
            plasgate_secret_key: optional_var("PLASGATE_SECRET_KEY"),
            plasgate_sender: optional_var_or("PLASGATE_SENDER", "Base"),
            telegram_bot_token: optional_var("TELEGRAM_BOT_TOKEN"),
            telegram_gateway_token: optional_var("TELEGRAM_GATEWAY_TOKEN"),
            google_client_id: optional_var("GOOGLE_CLIENT_ID"),
            cors_origins: {
                let raw = optional_var("CORS_ORIGINS");
                if raw.is_empty() {
                    let fe = optional_var_or("FRONTEND_URL", "http://localhost:5173");
                    vec![fe]
                } else {
                    raw.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                }
            },
            redis_url: non_empty_var("REDIS_URL"),
            tls_cert_path: non_empty_var("TLS_CERT_PATH"),
            tls_key_path: non_empty_var("TLS_KEY_PATH"),
            otel_service_name: optional_var_or("OTEL_SERVICE_NAME", "rust-grpc-auth"),
            metrics_port: optional_var_or("METRICS_PORT", "9090")
                .parse()
                .unwrap_or(9090),
            ws_port: optional_var_or("WS_PORT", "9091").parse().unwrap_or(9091),
            alert_chat_id: optional_var("ALERT_CHAT_ID"),
        }
    }
}

fn required_var(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| {
        panic!(
            "Environment variable `{}` is required but not set. \
             Check your .env file.",
            name
        )
    })
}

fn optional_var(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

fn optional_var_or(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

fn non_empty_var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.is_empty())
}
