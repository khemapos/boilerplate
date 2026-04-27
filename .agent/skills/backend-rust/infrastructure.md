# Infrastructure Utilities

32 utility modules in `internal/utils/`. All follow: constructor with config → `Arc<T>` wrapping → async-first.

## Communication

| Util | File | Purpose |
|---|---|---|
| Email | `email.rs` | Resend HTTP API — verification, password reset |
| SMS | `sms.rs` | Plasgate gateway — OTP delivery (Cambodia) |
| Telegram | `telegram.rs` | Bot API + Gateway API — OTP + admin alerts |
| Notifier | `notifier.rs` | `ResilientNotifier` — circuit breaker + retry across email/SMS/Telegram |
| Alerts | `alerts.rs` | `AlertHelper` — startup/shutdown/error alerts to Telegram admin chat |

## Auth & Security

| Util | File | Purpose |
|---|---|---|
| JWT | `jwt.rs` | Access/refresh token pair, previous secret rotation |
| Password | `password.rs` | Argon2 hashing + verification |
| Google | `google.rs` | Google One Tap ID token verification |
| HIBP | `hibp.rs` | Have I Been Pwned k-Anonymity password check |
| GeoIP | `geoip.rs` | IP geolocation via ip-api.com |

## Cache & State

| Util | File | Purpose |
|---|---|---|
| Cache | `cache.rs` | In-memory TTL cache with cleanup task |
| CacheBackend | `cache_trait.rs` | `trait CacheBackend { get, set, delete, exists, increment }` |
| Redis | `redis_cache.rs` | Redis `CacheBackend` impl (feature-gated `redis`) |
| FeatureFlags | `featureflags.rs` | PG-backed flags with 60s in-memory refresh |

## Events & Messaging

| Util | File | Purpose |
|---|---|---|
| EventBus | `eventbus.rs` | In-process pub/sub with typed event constants |
| Broadcaster | `broadcaster.rs` | Real-time notification fan-out (memory or Redis) |
| Webhook | `webhook.rs` | Outbound webhook dispatch + circuit breaker |
| WebSocket | `websocket.rs` | WS server for real-time notifications |

## Payment

| Util | File | Purpose |
|---|---|---|
| Bakong | `bakong.rs` | Bakong API client — deeplink + payment status polling |
| KHQR | `khqr.rs` | EMV-compliant QR builder (NBC Cambodia standard) |

## Resilience

| Util | File | Purpose |
|---|---|---|
| CircuitBreaker | `circuitbreaker.rs` | Trip after N failures, half-open recovery |
| Retry | `retry.rs` | Exponential backoff with jitter |
| Shutdown | `shutdown.rs` | `ShutdownCoordinator` — ordered component teardown |

## Observability

| Util | File | Purpose |
|---|---|---|
| Logger | `logger.rs` | tracing subscriber + startup banner + structured fields |
| OTEL | `otel.rs` | OpenTelemetry traces (feature-gated `otel`) |

## Data Helpers

| Util | File | Purpose |
|---|---|---|
| Validate | `validate.rs` | `Validator` builder — required, email, min/max_len, phone |
| ProtoConvert | `proto_convert.rs` | `to_proto_ts()`, `opt_ts()` — chrono → prost_types |
| Pagination | `pagination.rs` | Page/offset calculation helpers |
| Cron | `cron.rs` | `CronScheduler` for background jobs |

## Key Patterns

### CacheBackend Trait

```rust
#[async_trait::async_trait]
pub trait CacheBackend: Send + Sync {
    async fn get(&self, key: &str) -> Option<String>;
    async fn set(&self, key: &str, value: &str, ttl: Duration);
    async fn delete(&self, key: &str);
    async fn exists(&self, key: &str) -> bool;
    async fn increment(&self, key: &str, ttl: Duration) -> u64;
}
```

Implemented by `MemoryCache` and `RedisCache`. Injected as `Arc<dyn CacheBackend>`.

### EventBus

```rust
let event_bus = EventBus::new();

// Register handler
event_bus.on(EVENT_USER_REGISTERED, |payload| async move {
    // Handle event
});

// Emit (fire-and-forget)
let bus = self.event_bus.clone();
tokio::spawn(async move {
    bus.emit(EVENT_USER_REGISTERED, serde_json::json!({
        "user_id": user_id, "email": email
    })).await;
});
```

### ResilientNotifier

Wraps email/SMS/Telegram with circuit breakers and retry logic:
```rust
let notifier = Arc::new(ResilientNotifier::new(email, sms, telegram));
notifier.send_verification(&email, &token).await;
notifier.send_sms_otp(&phone, &code).await;
```

### ShutdownCoordinator

```rust
let mut shutdown = ShutdownCoordinator::new();
shutdown.register("side-channels", Duration::from_secs(2), || async { Ok(()) });
shutdown.register("cron-scheduler", Duration::from_secs(5), || async { Ok(()) });
let _ = shutdown.shutdown().await; // Runs in registration order with timeouts
```
