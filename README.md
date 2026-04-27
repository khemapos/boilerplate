# Anachak — Rust gRPC Microservice Platform

A production-ready multi-tenant gRPC backend built with **Rust**, **Tonic**, and **PostgreSQL**, featuring 11 services, real-time WebSocket notifications, Bakong KHQR payment integration, and enterprise-grade infrastructure.

## Architecture

```mermaid
graph TB
    Client["Client (gRPC / gRPC-Web)"]
    WS["WebSocket Client (:9091)"]

    subgraph Server["Tonic Server (:50050)"]
        CORS["CORS Layer"]
        GW["gRPC-Web Layer"]
        REC["Recovery Layer"]
        TO["Timeout Layer (30s)"]
        LOG["Logging Layer"]
        RID["Request ID (UUID v4)"]
        MET["Metrics Layer"]
        RL["Rate Limiter"]
        SUB["Subscription Guard"]

        subgraph Services["11 gRPC Services"]
            AUTH["AuthService (34 RPCs)"]
            COMP["CompanyService (18 RPCs)"]
            BILL["BillingService (7 RPCs)"]
            SUBS["SubscriptionService (4 RPCs)"]
            NOTIF["NotificationService (5 RPCs)"]
            COUPON["CouponService (7 RPCs)"]
            CURR["CurrencyService (3 RPCs)"]
            ROLE["RoleService (5 RPCs)"]
            BT["BusinessTypeService (5 RPCs)"]
            ACT["ActivityService (1 RPC)"]
            ADM["AdminService (9 RPCs)"]
        end

        HEALTH["grpc.health.v1"]
        REFL["Reflection v1"]
        INT["Auth Interceptor (JWT + Blacklist)"]
    end

    subgraph Infra["Infrastructure"]
        PG[(PostgreSQL)]
        CACHE["Cache (Memory / Redis)"]
        EVENTBUS["Event Bus (28 events)"]
        BC["Broadcaster (WS + Redis pub/sub)"]
        CRON["Cron Scheduler (5 jobs)"]
        WEBHOOK["Webhook Manager"]
    end

    subgraph External["External Services"]
        RESEND["Resend (Email)"]
        PLASGATE["Plasgate (SMS)"]
        TELEGRAM["Telegram (OTP + Alerts)"]
        GOOGLE["Google OAuth"]
        BAKONG["Bakong API (KHQR)"]
    end

    PROM["Prometheus (:9090)"]

    Client --> CORS --> GW --> REC --> TO --> LOG --> RID --> MET --> RL --> SUB
    SUB --> INT --> Services
    MET --> HEALTH
    MET --> REFL
    WS --> BC

    Services --> PG
    Services --> CACHE
    Services --> EVENTBUS
    EVENTBUS --> BC
    EVENTBUS --> WEBHOOK
    EVENTBUS --> CRON
    INT --> CACHE
    RL --> CACHE
    BILL --> BAKONG
    AUTH --> RESEND
    AUTH --> PLASGATE
    AUTH --> TELEGRAM
    AUTH --> GOOGLE
    MET -.-> PROM
```

### Directory Structure

```
main.rs                        # Server bootstrap, middleware + event wiring (~1200 lines)
internal/
├── config/
│   ├── env.rs                 # Environment variable loading (40+ vars)
│   ├── database.rs            # PostgreSQL pool + auto-migration
│   └── migrations.rs          # sqlx migration notes
├── interceptors/
│   ├── auth.rs                # JWT validation + timestamp-based blacklist
│   ├── rate_limit.rs          # Per-IP, per-method rate limiting (2 tiers)
│   ├── request_id.rs          # UUID v4 request tracing
│   ├── metrics.rs             # Prometheus counters, histograms, gauges
│   ├── logging.rs             # Gin-style request/response logging
│   ├── recovery.rs            # Panic recovery layer
│   ├── timeout.rs             # Per-request timeout enforcement
│   ├── subscription_guard.rs  # Subscription validity enforcement
│   └── subscription_checker.rs # PostgreSQL-backed subscription lookup
├── modules/
│   ├── auth/                  # 34 RPCs: register, login, 2FA, sessions, admin
│   ├── company/               # 18 RPCs: company, branch, member CRUD
│   ├── billing/               # 7 RPCs: plans, payments, KHQR, coupon discounts, streaming
│   ├── subscription/          # 4 RPCs: subscription lifecycle management
│   ├── notification/          # 5 RPCs: CRUD + gRPC streaming + WS broadcast
│   ├── coupon/                # 7 RPCs: creation, validation, redemption
│   ├── currency/              # 3 RPCs: multi-currency management
│   ├── role/                  # 5 RPCs: role template management
│   ├── businesstype/          # 5 RPCs: industry type presets
│   ├── activity/              # 1 RPC: auto-created activity log entries
│   └── admin/                 # 9 RPCs: admin dashboard controls
└── utils/
    ├── bakong.rs              # Bakong API client (KHQR deeplinks + payment status)
    ├── khqr.rs                # KHQR QR code builder (Cambodia payment standard)
    ├── broadcaster.rs         # WS + Redis pub/sub notification broadcaster
    ├── ws_notifications.rs    # WebSocket upgrade handler + frame codec
    ├── webhook.rs             # Webhook dispatch with retry + exponential backoff
    ├── eventbus.rs            # In-process pub/sub (28 event types)
    ├── notifier.rs            # Multi-channel notification router
    ├── alerts.rs              # Telegram admin alerts (startup/shutdown/errors)
    ├── cache.rs               # In-memory TTL cache (DashMap)
    ├── cache_trait.rs         # Cache abstraction trait
    ├── redis_cache.rs         # Redis cache implementation
    ├── circuitbreaker.rs      # Circuit breaker pattern
    ├── cron.rs                # Async cron scheduler (tokio)
    ├── email.rs               # Resend API (transactional emails)
    ├── error.rs               # Error scrubbing (AppError → gRPC Status)
    ├── featureflags.rs        # PostgreSQL-backed feature flags (auto-refresh)
    ├── geoip.rs               # IP geolocation via ip-api.com
    ├── google.rs              # Google OAuth token verification
    ├── hibp.rs                # Have I Been Pwned password check
    ├── jwt.rs                 # JWT creation & validation (key rotation)
    ├── logger.rs              # Gin-style dev / JSON prod logging
    ├── otel.rs                # OpenTelemetry tracing (optional feature flag)
    ├── pagination.rs          # Offset + cursor pagination helpers
    ├── password.rs            # Argon2 hashing
    ├── retry.rs               # Generic retry with backoff
    ├── shutdown.rs            # Ordered graceful shutdown coordinator
    ├── sms.rs                 # Plasgate SMS OTP
    ├── telegram.rs            # Telegram Gateway + Bot API OTP
    ├── validate.rs            # Input validators
    └── websocket.rs           # Channel-based pub/sub hub
```

## Features

### Multi-Tenant Platform (11 gRPC Services)

| Service | RPCs | Assertions | Description |
|---------|------|------------|-------------|
| **AuthService** | 34 | 81 | Register, login, 2FA (TOTP), sessions, phone/email/Telegram OTP, Google OAuth, admin controls |
| **CompanyService** | 18 | 81 | Company CRUD, branch management, member roles, multi-tenancy |
| **BillingService** | 7 | 58 | Plan listing, payment creation (KHQR), coupon discounts, status filtering, streaming payment watch |
| **SubscriptionService** | 4 | 25 | Subscription lifecycle (trial → active → grace → expired) |
| **NotificationService** | 5 | 55 | CRUD + real-time gRPC streaming + WebSocket broadcast |
| **CouponService** | 7 | 46 | Coupon creation, validation, redemption with usage limits |
| **CurrencyService** | 3 | 26 | Multi-currency management (USD, KHR, VND, CNY, THB) |
| **RoleService** | 5 | 62 | Role template management with permission sets |
| **BusinessTypeService** | 5 | 69 | Industry presets (28 types: restaurant, hotel, retail, etc.) |
| **ActivityService** | 1 | — | Auto-created activity log with event bus integration |
| **AdminService** | 9 | 77 | User management, banning, sessions, audit logs, feature flags |
| **Realtime** | — | 12 | WebSocket auth + notification delivery + gRPC streaming |

> **Total: 11 services, 98 RPCs, 592+ test assertions across 11 test suites**

### Bakong KHQR Payment Integration

- **KHQR QR Generation** — Builds Cambodia-standard KHQR payloads with MD5 hash
- **Deeplink Generation** — Bakong API integration for mobile payment links
- **Coupon Discounts** — `fixed`, `percentage`, and `trial_extension` coupon types applied at payment creation
- **Payment Status Polling** — `WatchPaymentStatus` streams real-time status every 5s
- **Payment History Filtering** — Filter by `status` (pending, completed, cancelled, expired)
- **Multi-Currency** — Auto-converts USD ↔ KHR at configurable exchange rate
- **Configurable** — Merchant name, city, account ID via environment variables

### Real-Time Notifications

```mermaid
sequenceDiagram
    participant Client
    participant WebSocket(:9091)
    participant gRPC(:50050)
    participant EventBus
    participant Redis(pub/sub)

    Client->>WebSocket(:9091): Upgrade (JWT + company_id + branch_id)
    WebSocket(:9091)-->>Client: connected event

    Note over gRPC(:50050): AddMember RPC called
    gRPC(:50050)->>EventBus: emit("member.added", payload)
    EventBus->>Redis(pub/sub): PUBLISH (cross-instance)
    Redis(pub/sub)->>WebSocket(:9091): fan-out
    WebSocket(:9091)-->>Client: {type, title, body}
```

- **WebSocket** — Authenticated upgrade on `:9091` with JWT + company/branch scoping
- **gRPC Streaming** — `StreamNotifications` RPC for long-lived server-push
- **Redis Pub/Sub** — Cross-instance fan-out for horizontal scaling
- **Event-Driven** — 7 event types auto-create + broadcast notifications

### Event-Driven Architecture

28 event types with automatic handler wiring:

| Category | Events | Actions |
|----------|--------|---------|
| **Auth** | `user.registered`, `user.login`, `user.deleted`, `password_changed`, `password_reset` | Webhook, logging |
| **Company** | `company.created/updated/deleted/restored`, `branch.*`, `member.*` | Webhook, activity, notification |
| **Billing** | `payment.completed`, `subscription.created/renewed/expired`, `coupon.*` | Webhook, activity, notification |

Each event automatically triggers:
1. **Activity Log** — Persisted to PostgreSQL (17 event types)
2. **Notification** — Created + broadcast via WS/gRPC (7 event types)
3. **Webhook** — HTTP POST with retry + exponential backoff
4. **Logging** — Structured tracing at info/debug level

### Security

- **Account Lockout** — 5 failed attempts in 15 min → temporary lock
- **JWT Blacklist** — Timestamp-based revocation on security events
- **Rate Limiting** — Per-IP + per-user, strict (30/min) and default (300/min) tiers
- **Subscription Guard** — Middleware enforces valid subscription per company
- **Error Scrubbing** — Internal errors never exposed to clients
- **Audit Log** — IP, user-agent, GeoIP enrichment
- **HIBP Check** — Passwords checked against breach database
- **Optional TLS** — Certificate-based transport encryption

### Infrastructure

- **gRPC-Web + CORS** — Browser-compatible via `tonic-web`
- **Health Checks** — `grpc.health.v1` with all 11 services registered
- **Prometheus Metrics** — Request counters, duration histograms, in-flight gauge
- **OpenTelemetry** — Distributed tracing (opt-in via `--features otel`)
- **Graceful Shutdown** — Ordered LIFO teardown with per-component timeouts
- **Feature Flags** — PostgreSQL-backed, auto-refresh every 60s
- **Circuit Breaker** — Protects external service calls

### Cron Scheduler (5 Jobs)

| Job | Interval | Description |
|-----|----------|-------------|
| `expired-otp-cleanup` | 1h | Delete expired OTP documents |
| `expired-session-cleanup` | 1h | Delete expired sessions |
| `audit-log-retention` | 24h | Prune audit logs > 90 days |
| `subscription-expiry-check` | 15min | Deactivate + notify expired subscriptions past grace |
| `broadcaster-channel-cleanup` | 5min | Remove empty WS channels |

## Quick Start

### Prerequisites

- [Rust](https://rustup.rs/) (1.85+)
- [PostgreSQL](https://www.postgresql.org/download/) (16+, running on localhost:5432)
- [protoc](https://grpc.io/docs/protoc-installation/) (Protocol Buffer compiler)

### Local Development

```bash
# Clone and configure
cp .env.example .env
# Edit .env with your credentials

# Build and run
cargo build && cargo run

# Development (hot reload)
cargo install cargo-watch
cargo watch -x run
```

The server starts on:
- **gRPC**: `0.0.0.0:50050`
- **Metrics**: `0.0.0.0:9090`
- **WebSocket**: `0.0.0.0:9091`

### Docker

```bash
# Start PostgreSQL + server
docker compose up -d

# With Redis + pgAdmin GUI
docker compose --profile debug up -d

# View logs
docker compose logs -f server
```

## Environment Variables

| Variable | Required | Default | Description |
|----------|----------|---------|-------------|
| `DATABASE_URL` | ✅ | | PostgreSQL connection string |
| `GRPC_HOST` | ✅ | | Server bind address |
| `GRPC_PORT` | ✅ | | gRPC server port |
| `JWT_SECRET` | ✅ | | JWT signing secret |
| `JWT_ACCESS_EXPIRY_SECS` | ✅ | | Access token TTL |
| `JWT_REFRESH_EXPIRY_SECS` | ✅ | | Refresh token TTL |
| `JWT_SECRET_PREVIOUS` | ❌ | | Old secret for rotation |
| `RUST_LOG` | ❌ | `info` | Log level filter |
| `RUST_LOG_JSON` | ❌ | | Set `1` for JSON logs |
| `REDIS_URL` | ❌ | | Redis (enables shared cache + pub/sub) |
| `METRICS_PORT` | ❌ | `9090` | Prometheus HTTP port |
| `WS_PORT` | ❌ | `9091` | WebSocket notification port |
| `TLS_CERT_PATH` | ❌ | | TLS certificate (PEM) |
| `TLS_KEY_PATH` | ❌ | | TLS private key (PEM) |
| **Payment** | | | |
| `BAKONG_EMAIL` | ❌ | | Bakong account email |
| `BAKONG_TOKEN` | ❌ | | Bakong API token |
| `BAKONG_ACCOUNT_ID` | ❌ | | Bakong merchant account |
| `BAKONG_MERCHANT_NAME` | ❌ | | KHQR merchant name |
| `BAKONG_MERCHANT_CITY` | ❌ | | KHQR merchant city |
| `KHR_EXCHANGE_RATE` | ❌ | `4100` | USD → KHR exchange rate |
| **Observability** | | | |
| `OTEL_SERVICE_NAME` | ❌ | `rust-grpc-auth` | OpenTelemetry service name |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | ❌ | | OTLP exporter endpoint |
| **Email / SMS / Telegram** | | | |
| `RESEND_API_KEY` | ❌ | | Resend API key |
| `EMAIL_FROM` | ❌ | | Sender email |
| `EMAIL_FROM_NAME` | ❌ | | Sender name |
| `FRONTEND_URL` | ❌ | | Frontend URL for email links |
| `PLASGATE_PRIVATE_KEY` | ❌ | | SMS private key |
| `PLASGATE_SECRET_KEY` | ❌ | | SMS secret key |
| `PLASGATE_SENDER` | ❌ | | SMS sender ID |
| `TELEGRAM_BOT_TOKEN` | ❌ | | Telegram Bot API |
| `TELEGRAM_GATEWAY_TOKEN` | ❌ | | Telegram Gateway API |
| `GOOGLE_CLIENT_ID` | ❌ | | Google OAuth client ID |
| `CORS_ORIGINS` | ❌ | | Allowed origins (comma-separated) |
| `ALERT_CHAT_ID` | ❌ | | Telegram admin alert chat |

> **Note:** Optional services gracefully degrade to logging when not configured.

## Testing

### Integration Test Suite (11 suites, 592+ assertions)

All 11 test suites pass with **0 failures**:

```
╔══════════════════════════════════════════════════╗
║       Results Summary                            ║
╠══════════════════════════════════════════════════╣
║  ✓ Auth                          81 assertions   ║
║  ✓ BusinessType                  69 assertions   ║
║  ✓ Company                       81 assertions   ║
║  ✓ Currency                      26 assertions   ║
║  ✓ Billing                       58 assertions   ║
║  ✓ Subscription                  25 assertions   ║
║  ✓ Coupon                        46 assertions   ║
║  ✓ Role                          62 assertions   ║
║  ✓ Notification+Activity         55 assertions   ║
║  ✓ Admin                         77 assertions   ║
║  ✓ Realtime                      12 assertions   ║
╠══════════════════════════════════════════════════╣
║  11/11 PASSED  in ~33s                           ║
╚══════════════════════════════════════════════════╝
```

```bash
# Prerequisites
brew install grpcurl

# Run all 11 test suites
ruby scripts/test_all.rb

# Individual suites
ruby scripts/auth.rb          # Auth (34 RPCs, 81 assertions)
ruby scripts/company.rb       # Company/Branch/Member (18 RPCs, 81 assertions)
ruby scripts/billing.rb       # Billing + KHQR + coupons (58 assertions)
ruby scripts/subscription.rb  # Subscription lifecycle (25 assertions)
ruby scripts/notification.rb  # Notification + Activity (55 assertions)
ruby scripts/coupon.rb        # Coupon management (46 assertions)
ruby scripts/currency.rb      # Currency management (26 assertions)
ruby scripts/role.rb          # Role templates (62 assertions)
ruby scripts/businesstype.rb  # Business type presets (69 assertions)
ruby scripts/admin.rb         # Admin controls (77 assertions)
ruby scripts/realtime.rb      # WebSocket + streaming (12 assertions)
```

### Manual Testing

```bash
# Standard gRPC Health Check
grpcurl -plaintext localhost:50050 grpc.health.v1.Health/Check

# Register
grpcurl -plaintext -d '{
  "email": "test@example.com",
  "username": "testuser",
  "password": "password123",
  "firstName": "Test"
}' localhost:50050 auth.AuthService/Register

# Login
grpcurl -plaintext -d '{
  "identifier": "test@example.com",
  "password": "password123"
}' localhost:50050 auth.AuthService/Login

# WebSocket notifications
websocat "ws://localhost:9091/ws?token=<JWT>&company_id=<ID>&branch_id=<ID>"

# Prometheus metrics
curl http://localhost:9090/metrics
```

## Frontend Integration (gRPC-Web)

```bash
# Generate TypeScript client
brew install bufbuild/buf/buf
buf dep update && buf generate

# Install dependencies
npm install @connectrpc/connect @connectrpc/connect-web @bufbuild/protobuf
```

```typescript
import { createClient } from "@connectrpc/connect";
import { createGrpcWebTransport } from "@connectrpc/connect-web";
import { AuthService } from "./generated/ts/auth_connect";

const transport = createGrpcWebTransport({
  baseUrl: "http://localhost:50050",
});

const client = createClient(AuthService, transport);

const res = await client.login({
  identifier: "user@example.com",
  password: "password123",
});
```

## CI/CD

GitHub Actions pipeline on every push/PR to `main`:

1. **Check** — `cargo fmt --check`, `cargo clippy -D warnings`, `cargo build --release`
2. **Test** — PostgreSQL service container, builds server, runs Ruby test suite
3. **Docker** — Build + push to GHCR with SHA + `latest` tags

```bash
# Run checks locally
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

## Tech Stack

| Component | Technology |
|-----------|-----------|
| Language | Rust 1.85+ |
| gRPC | Tonic 0.12 (with TLS + gRPC-Web) |
| Database | PostgreSQL (sqlx 0.8) |
| Cache | DashMap (in-memory) / Redis (opt) |
| Auth | JWT (jsonwebtoken) + Argon2 |
| 2FA | TOTP (totp-rs) |
| Payments | Bakong API + KHQR |
| Real-time | WebSocket + Redis pub/sub |
| Email | Resend API |
| SMS | Plasgate API |
| Telegram | Gateway + Bot API |
| Google | OAuth2 tokeninfo |
| IDs | ULID |
| Tracing | OpenTelemetry (opt) |
| Metrics | Prometheus |
| Logging | tracing + tracing-subscriber |
| Codegen | Buf (buf.yaml) |
| CI/CD | GitHub Actions |
| Container | Docker (multi-stage) + Compose |

## License

MIT
