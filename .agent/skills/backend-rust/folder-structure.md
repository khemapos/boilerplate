# Folder Structure

## Complete Tree

```
anachak_rust/
├── main.rs                               # Binary entry point → calls startup::run()
├── build.rs                              # tonic-build proto compilation
├── Cargo.toml                            # Dependencies + feature flags (otel, redis)
│
├── internal/                             # ── Private application code
│   ├── mod.rs                            # Re-exports: config, interceptors, modules, startup, utils
│   │
│   ├── config/
│   │   ├── mod.rs                        # Re-exports
│   │   ├── env.rs                        # AppConfig struct + from_env() (all env vars)
│   │   ├── database.rs                   # PgPool initialization + migration runner
│   │   └── migrations.rs                 # Migration file list
│   │
│   ├── interceptors/                     # ── gRPC middleware (Tower layers + Tonic interceptor)
│   │   ├── mod.rs                        # Re-exports
│   │   ├── auth.rs                       # AuthInterceptor — JWT validation + blacklist + context injection
│   │   ├── logging.rs                    # LoggingLayer — structured request/response logging
│   │   ├── metrics.rs                    # MetricsLayer — Prometheus counters + histograms
│   │   ├── rate_limit.rs                 # RateLimitLayer — per-IP rate limiting via cache
│   │   ├── recovery.rs                   # RecoveryLayer — panic recovery → gRPC Internal
│   │   ├── request_id.rs                 # RequestIdLayer — UUID generation/propagation
│   │   ├── subscription_checker.rs       # PgSubscriptionChecker — DB lookup for sub status
│   │   ├── subscription_guard.rs         # SubscriptionGuardLayer — enforces sub requirements
│   │   └── timeout.rs                    # TimeoutLayer — 30s request deadline
│   │
│   ├── modules/                          # ── Business domain modules (11 modules)
│   │   ├── mod.rs                        # Re-exports all modules
│   │   ├── auth/                         # Authentication & user management
│   │   │   ├── auth.rs                   #   Domain models: AuthUserModel, SessionModel, OtpRecord, AuditLog
│   │   │   ├── auth_repo.rs              #   PostgreSQL CRUD (users, sessions, OTPs, audit)
│   │   │   ├── auth_service.rs           #   gRPC impl (70KB, 30+ RPCs)
│   │   │   └── mod.rs
│   │   ├── billing/                      # Payment processing
│   │   │   ├── billing.rs                #   PaymentModel, KHQRData, status constants
│   │   │   ├── billing_repo.rs           #   Insert, FindByID, ListByCompany, CompletePayment
│   │   │   ├── billing_service.rs        #   KHQR generation, Bakong polling, server streaming
│   │   │   └── mod.rs
│   │   ├── company/                      # Multi-tenant company/branch/member
│   │   ├── businesstype/                 # Industry presets (28 types)
│   │   ├── subscription/                 # Plan lifecycle
│   │   ├── coupon/                       # Coupon system
│   │   ├── role/                         # RBAC
│   │   ├── currency/                     # Exchange rates
│   │   ├── notification/                 # In-app notifications
│   │   ├── activity/                     # Activity logging
│   │   └── admin/                        # Admin operations
│   │
│   ├── startup/                          # ── Server bootstrap
│   │   ├── mod.rs                        # run() — main entry: env → DB → services → gRPC → shutdown
│   │   ├── proto.rs                      # Proto module re-exports + FILE_DESCRIPTOR_SET
│   │   ├── events.rs                     # register_all() — event bus handler wiring
│   │   ├── cron_jobs.rs                  # register_and_start() — scheduled background tasks
│   │   └── http_server.rs               # spawn() — metrics HTTP + WebSocket notification servers
│   │
│   └── utils/                            # ── Shared infrastructure (32 files)
│       ├── mod.rs                        # Re-exports
│       ├── alerts.rs                     # Telegram admin alert helpers
│       ├── bakong.rs                     # Bakong payment API client
│       ├── broadcaster.rs               # Real-time notification broadcaster
│       ├── cache.rs                      # In-memory TTL cache
│       ├── cache_trait.rs                # CacheBackend trait (Redis/Memory)
│       ├── circuitbreaker.rs             # Circuit breaker for external APIs
│       ├── cron.rs                       # CronScheduler for background jobs
│       ├── email.rs                      # Resend email client
│       ├── error.rs                      # AppError enum + ErrorCode + From<sqlx::Error>
│       ├── eventbus.rs                   # In-process pub/sub (event constants)
│       ├── featureflags.rs               # PostgreSQL-backed feature flags (60s refresh)
│       ├── geoip.rs                      # IP geolocation (ip-api.com)
│       ├── google.rs                     # Google One Tap ID token verification
│       ├── hibp.rs                       # Have I Been Pwned password check (k-Anonymity)
│       ├── jwt.rs                        # JWT access/refresh token pair + rotation
│       ├── khqr.rs                       # KHQR QR code builder (EMV-compliant, NBC standard)
│       ├── logger.rs                     # Structured tracing subscriber + startup banner
│       ├── notifier.rs                   # ResilientNotifier (circuit breaker + retry across channels)
│       ├── otel.rs                       # OpenTelemetry setup (feature-gated)
│       ├── pagination.rs                 # Pagination helpers
│       ├── password.rs                   # Argon2 hashing + verification
│       ├── proto_convert.rs              # to_proto_ts(), opt_ts() — chrono → prost_types
│       ├── redis_cache.rs                # Redis-backed CacheBackend (feature-gated)
│       ├── retry.rs                      # Exponential backoff retry logic
│       ├── shutdown.rs                   # ShutdownCoordinator — ordered graceful shutdown
│       ├── sms.rs                        # Plasgate SMS gateway
│       ├── telegram.rs                   # Telegram bot + gateway
│       ├── validate.rs                   # Validator builder (required, min_len, email, etc.)
│       ├── webhook.rs                    # Outbound webhook dispatch + circuit breaker
│       ├── websocket.rs                  # WebSocket server for real-time notifications
│       └── ws_notifications.rs           # WebSocket notification message types
│
├── proto/                                # ── Protocol Buffer definitions (source of truth)
│   ├── auth.proto                        #   ~33 RPCs (login, register, 2FA, sessions, admin...)
│   ├── company.proto                     #   ~20 RPCs (companies, branches, members, onboarding)
│   ├── admin.proto                       #   Admin operations
│   ├── billing.proto                     #   7 RPCs (payments, KHQR, Bakong, streaming)
│   ├── businesstype.proto                #   Industry types, pricing, module presets
│   ├── coupon.proto                      #   Coupon CRUD + validation + redemption
│   ├── role.proto                        #   Role/permission management
│   ├── subscription.proto                #   Plan lifecycle
│   ├── notification.proto                #   Notification delivery
│   ├── currency.proto                    #   Exchange rate management
│   ├── activity.proto                    #   Activity logging
│   └── health.proto                      #   Health probes
│
├── migrations/                           # ── PostgreSQL migrations (forward-only)
│   ├── 001_initial_schema.sql            #   14 tables — full schema
│   ├── 002_seed_business_types.sql       #   28 business type presets
│   ├── 003_cascade_owner_delete.sql      #   CASCADE on owner delete
│   ├── 004_payment_idempotency.sql       #   Idempotency key column
│   └── 005_cascade_subscriptions_payments.sql  #   CASCADE sub/payment deletes
│
├── scripts/                              # ── Ruby integration test scripts (12 files)
├── k8s/                                  # ── Kubernetes manifests (Kustomize)
├── .github/workflows/ci.yml             # ── GitHub Actions CI
├── Dockerfile                            # ── Multi-stage Rust build
├── docker-compose.yml                    # ── Local dev (Postgres + app)
└── web/                                  # ── Frontend (TanStack Start + React)
```

## Key Directories

### `internal/startup/` — Server Bootstrap

```
run() ──→ Env → DB → Shared Services → gRPC Server → HTTP/WS → Cron → Shutdown
                           ↓
         For each module: ServiceImpl::new(&database, deps...) → .add_service(Server::with_interceptor(...))
```

### `internal/modules/` — Business Logic

Each module is a self-contained package. Cross-module data access uses shared `PgPool` to create repos from other modules (e.g., `BillingServiceImpl` creates `SubscriptionRepo`, `CompanyRepo`).

### `internal/utils/` — Shared Infrastructure

Stateless utilities and infrastructure clients. Every util follows:
- Constructor: `::new(&config_field, ...)`
- Wrapped in `Arc<T>` for sharing across services
- Async-first via tokio

### `proto/` → `build.rs`

Proto files are the **source of truth**. `build.rs` compiles them via `tonic-build`:
```rust
tonic_build::configure()
    .build_server(true)
    .build_client(false)
    .file_descriptor_set_path(out_dir.join("proto_descriptor.bin"))
    .compile_protos(&protos, &["proto/"])?;
```

## Table Names

| Module | PostgreSQL Tables |
|---|---|
| auth | `auth_users`, `sessions`, `otps`, `audit_logs` |
| company | `companies`, `branches`, `members`, `user_contexts` |
| billing | `payments` |
| subscription | `subscriptions` |
| coupon | `coupons`, `coupon_redemptions` |
| businesstype | `business_types` |
| role | `roles` |
| currency | `exchange_rates` |
| notification | `notifications` |
| activity | `activities` |
| system | `feature_flags`, `webhooks` |
