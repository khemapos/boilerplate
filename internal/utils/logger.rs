use std::io::{self, IsTerminal};

use tracing::Level;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::EnvFilter;

// ── ANSI Colors ─────────────────────────────────────────────────────────────

pub const RESET: &str = "\x1b[0m";
pub const RED: &str = "\x1b[31m";
pub const GREEN: &str = "\x1b[32m";
pub const YELLOW: &str = "\x1b[33m";
pub const BLUE: &str = "\x1b[34m";
pub const PURPLE: &str = "\x1b[35m";
pub const CYAN: &str = "\x1b[36m";
pub const WHITE: &str = "\x1b[37m";
pub const GRAY: &str = "\x1b[90m";
pub const BOLD: &str = "\x1b[1m";

const BG_RED: &str = "\x1b[41m";
const BG_YELLOW: &str = "\x1b[43m";
const BG_BLUE: &str = "\x1b[44m";

// ── Time formatter (HH:MM:SS only, like the Go version) ────────────────────

struct TimeOnly;

impl FormatTime for TimeOnly {
    fn format_time(&self, w: &mut tracing_subscriber::fmt::format::Writer<'_>) -> std::fmt::Result {
        let now = chrono::Local::now();
        write!(w, "{}", now.format("%H:%M:%S"))
    }
}

// ── Dev layer: colorized Gin-style log lines ────────────────────────────────

struct DevFormatter {
    use_colors: bool,
}

impl<S, N> tracing_subscriber::fmt::FormatEvent<S, N> for DevFormatter
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
    N: for<'a> tracing_subscriber::fmt::FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &tracing_subscriber::fmt::FmtContext<'_, S, N>,
        mut writer: tracing_subscriber::fmt::format::Writer<'_>,
        event: &tracing::Event<'_>,
    ) -> std::fmt::Result {
        let meta = event.metadata();
        let level = *meta.level();
        let now = chrono::Local::now().format("%H:%M:%S");

        if self.use_colors {
            // Timestamp
            write!(writer, "{GRAY}{now}{RESET}")?;

            // Level badge
            match level {
                Level::ERROR => write!(writer, " {BG_RED}{WHITE}{BOLD} ERR {RESET}")?,
                Level::WARN => write!(writer, " {BG_YELLOW}{WHITE}{BOLD} WRN {RESET}")?,
                Level::INFO => write!(writer, " {BG_BLUE}{WHITE}{BOLD} INF {RESET}")?,
                _ => write!(writer, " {GRAY}{BOLD} DBG {RESET}")?,
            }
            write!(writer, " ")?;

            // Message
            write!(writer, "{WHITE}{BOLD}")?;
            let mut visitor = MessageVisitor::new();
            event.record(&mut visitor);
            write!(writer, "{}{RESET}", visitor.message)?;

            // Fields
            for (key, value) in visitor.fields {
                write!(writer, " {CYAN}{key}{RESET}={GREEN}{value}{RESET}")?;
            }
        } else {
            write!(writer, "{now}")?;
            match level {
                Level::ERROR => write!(writer, " ERR ")?,
                Level::WARN => write!(writer, " WRN ")?,
                Level::INFO => write!(writer, " INF ")?,
                _ => write!(writer, " DBG ")?,
            }
            let mut visitor = MessageVisitor::new();
            event.record(&mut visitor);
            write!(writer, "{}", visitor.message)?;
            for (key, value) in visitor.fields {
                write!(writer, " {key}={value}")?;
            }
        }

        // Span fields
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                let extensions = span.extensions();
                if let Some(fields) =
                    extensions.get::<tracing_subscriber::fmt::FormattedFields<N>>()
                {
                    if !fields.is_empty() {
                        if self.use_colors {
                            write!(writer, " {GRAY}{fields}{RESET}")?;
                        } else {
                            write!(writer, " {fields}")?;
                        }
                    }
                }
            }
        }

        writeln!(writer)
    }
}

// ── Visitor to extract message + fields from tracing events ─────────────────

struct MessageVisitor {
    message: String,
    fields: Vec<(String, String)>,
}

impl MessageVisitor {
    fn new() -> Self {
        Self {
            message: String::new(),
            fields: Vec::new(),
        }
    }
}

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{:?}", value).trim_matches('"').to_string();
        } else {
            self.fields.push((
                field.name().to_string(),
                format!("{:?}", value).trim_matches('"').to_string(),
            ));
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.fields
                .push((field.name().to_string(), value.to_string()));
        }
    }

    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        self.fields
            .push((field.name().to_string(), value.to_string()));
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        self.fields
            .push((field.name().to_string(), value.to_string()));
    }

    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        self.fields
            .push((field.name().to_string(), value.to_string()));
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        self.fields
            .push((field.name().to_string(), value.to_string()));
    }
}

// ── Public API ──────────────────────────────────────────────────────────────

/// Initializes the global tracing subscriber.
/// - **development**: colorized Gin-style output to stdout
/// - **production**: JSON structured output to stdout with `service` field
pub fn init(service: &str, environment: &str) {
    let is_prod = environment == "production";
    let use_colors = !is_prod && io::stdout().is_terminal();

    if is_prod {
        // JSON for production — machine-readable, includes service tag
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_env_filter(EnvFilter::from_default_env())
            .with_target(false)
            .with_timer(TimeOnly)
            .finish();

        // Add service field via a layer — or just set it globally
        tracing::subscriber::set_global_default(subscriber)
            .expect("Failed to set tracing subscriber");

        tracing::info!(service = service, "Logger initialized (production/JSON)");
    } else {
        // Colorized dev output
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::from_default_env())
            .event_format(DevFormatter { use_colors })
            .finish();

        tracing::subscriber::set_global_default(subscriber)
            .expect("Failed to set tracing subscriber");
    }
}

// ── Lifecycle banners ───────────────────────────────────────────────────────

/// Prints a boxed startup banner (colorized in dev, structured in prod).
pub fn log_startup(service: &str, port: &str, environment: &str, metrics_port: u16, ws_port: u16) {
    let use_colors = environment != "production" && io::stdout().is_terminal();

    if use_colors {
        let box_w: usize = 46;
        let repeat = |s: &str, n: usize| s.repeat(n);
        let pad = |s: &str, w: usize| {
            let vis_len = s.chars().count();
            if vis_len >= w {
                s.to_string()
            } else {
                format!("{}{}", s, " ".repeat(w - vis_len))
            }
        };

        let line1 = pad(
            &format!("🚀 {} API Server", service.to_uppercase()),
            box_w - 6,
        );
        let line2 = pad(&format!("➜  gRPC:      :{port}"), box_w - 6);
        let line3 = pad(&format!("➜  Metrics:   :{metrics_port}"), box_w - 6);
        let line4 = pad(&format!("➜  WebSocket: :{ws_port}"), box_w - 6);
        let line5 = pad(&format!("➜  Mode:      {environment}"), box_w - 6);
        let line6 = pad(
            &format!("➜  Rust:      v{}", env!("CARGO_PKG_VERSION")),
            box_w - 6,
        );

        println!();
        println!("  {CYAN}┌{}┐{RESET}", repeat("─", box_w));
        println!("  {CYAN}│{}│{RESET}", repeat(" ", box_w));
        println!("  {CYAN}│{RESET}   {GREEN}{BOLD}{line1}{RESET}  {CYAN}│{RESET}");
        println!("  {CYAN}│{}│{RESET}", repeat(" ", box_w));
        println!("  {CYAN}│{RESET}   {WHITE}{line2}{RESET}   {CYAN}│{RESET}");
        println!("  {CYAN}│{RESET}   {WHITE}{line3}{RESET}   {CYAN}│{RESET}");
        println!("  {CYAN}│{RESET}   {WHITE}{line4}{RESET}   {CYAN}│{RESET}");
        println!("  {CYAN}│{RESET}   {GRAY}{line5}{RESET}   {CYAN}│{RESET}");
        println!("  {CYAN}│{RESET}   {GRAY}{line6}{RESET}   {CYAN}│{RESET}");
        println!("  {CYAN}│{}│{RESET}", repeat(" ", box_w));
        println!("  {CYAN}└{}┘{RESET}", repeat("─", box_w));
        println!();
    } else {
        tracing::info!(
            port = port,
            metrics_port = metrics_port,
            ws_port = ws_port,
            environment = environment,
            version = env!("CARGO_PKG_VERSION"),
            "🚀 {} SERVICE STARTING",
            service.to_uppercase()
        );
    }
}

/// Logs that the service is ready to accept connections.
pub fn log_ready(service: &str, port: &str) {
    let use_colors = io::stdout().is_terminal();
    if use_colors {
        tracing::info!(
            "{GREEN}{BOLD}✅ {} service is ready on port {port}{RESET}",
            service
        );
        tracing::info!("{GRAY}Press Ctrl+C to stop{RESET}");
    } else {
        tracing::info!("✅ {} service is ready on port {port}", service);
    }
}

/// Logs graceful shutdown message.
pub fn log_shutdown() {
    let use_colors = io::stdout().is_terminal();
    if use_colors {
        tracing::info!("{YELLOW}🛑 Received shutdown signal, shutting down gracefully...{RESET}");
    } else {
        tracing::info!("🛑 Received shutdown signal, shutting down gracefully...");
    }
}

/// Logs database connection status.
pub fn log_connection(database: &str, success: bool) {
    let use_colors = io::stdout().is_terminal();
    if success {
        if use_colors {
            tracing::info!("{GREEN}✅ Successfully connected to {database}{RESET}");
        } else {
            tracing::info!("✅ Successfully connected to {database}");
        }
    } else {
        tracing::error!("❌ Failed to connect to {database}");
    }
}

/// Logs an operation with context.
pub fn log_operation(operation: &str, user_id: &str, details: &str) {
    if !user_id.is_empty() {
        tracing::info!("📝 {operation} | User: {user_id} | {details}");
    } else {
        tracing::info!("📝 {operation} | {details}");
    }
}

/// Logs security-related events.
pub fn log_security(event: &str, user_id: &str, ip_address: &str, details: &str) {
    let use_colors = io::stdout().is_terminal();
    if use_colors {
        tracing::warn!("{YELLOW}{BOLD}🔐 SECURITY: {event} | User: {user_id} | IP: {ip_address} | {details}{RESET}");
    } else {
        tracing::warn!("🔐 SECURITY: {event} | User: {user_id} | IP: {ip_address} | {details}");
    }
}
