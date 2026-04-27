# Interceptor & Layer Chain

The gRPC server applies middleware in a specific order using Tower layers and a Tonic interceptor.

## Layer Stack (Applied Order)

Layers are applied in **reverse declaration order** — the first declared layer is the **outermost** (runs first on request, last on response).

```rust
builder
    .accept_http1(true)           // Enable gRPC-Web over HTTP/1
    .layer(cors)                  // 1. CORS — allow browser gRPC-Web
    .layer(GrpcWebLayer::new())   // 2. gRPC-Web — translate HTTP/1 → gRPC
    .layer(RecoveryLayer)         // 3. Panic Recovery — catch panics → Status::Internal
    .layer(TimeoutLayer::new(30s))// 4. Timeout — 30s deadline per request
    .layer(LoggingLayer)          // 5. Logging — structured tracing per request
    .layer(RequestIdLayer)        // 6. Request ID — UUID propagation
    .layer(MetricsLayer::new(..)) // 7. Metrics — Prometheus counters + histograms
    .layer(RateLimitLayer::new(..))// 8. Rate Limit — per-IP throttling
    .layer(SubscriptionGuardLayer::new(..)) // 9. Subscription Guard — enforces active sub
```

Each **service** is then wrapped with the `AuthInterceptor`:
```rust
.add_service(AuthServiceServer::with_interceptor(
    auth_service,
    interceptor.clone(),
))
```

## Request Lifecycle

```
Client Request
    │
    ▼
┌─────────────────┐
│  1. CORS        │  Allow-Origin, Methods, Headers for browser gRPC-Web
├─────────────────┤
│  2. gRPC-Web    │  Translate HTTP/1.1 ↔ gRPC (Content-Type: application/grpc-web)
├─────────────────┤
│  3. Recovery    │  catch_unwind → Status::internal("Internal server error")
├─────────────────┤
│  4. Timeout     │  30s deadline (configurable)
├─────────────────┤
│  5. Logging     │  tracing span: method, duration, status
├─────────────────┤
│  6. Request ID  │  Generate/propagate x-request-id header
├─────────────────┤
│  7. Metrics     │  grpc_requests_total, grpc_request_duration_seconds
├─────────────────┤
│  8. Rate Limit  │  Per-IP check against cache backend
├─────────────────┤
│  9. Sub Guard   │  Check active subscription for guarded RPCs
├─────────────────┤
│ 10. Auth (Tonic)│  JWT validation → inject x-user-id, x-user-role into metadata
├─────────────────┤
│ 11. RPC Handler │  Business logic (ServiceImpl method)
└─────────────────┘
```

## Individual Layer Details

### 1. CORS Layer

```rust
CorsLayer::new()
    .allow_origin(AllowOrigin::list(allowed_origins))
    .allow_headers([CONTENT_TYPE, AUTHORIZATION, "x-grpc-web", "grpc-timeout", "x-user-agent", "x-request-id"])
    .allow_methods([GET, POST, OPTIONS])
    .expose_headers(["grpc-status", "grpc-message", "x-request-id"])
```

### 2. gRPC-Web Layer

Translates browser-compatible `application/grpc-web+proto` to native gRPC. Required for `@connectrpc/connect-web` and `grpc-web` frontends.

### 3. Recovery Layer

Catches Rust panics within request handlers and converts them to `Status::internal("Internal server error")`. Prevents server crashes.

### 4. Timeout Layer

```rust
TimeoutLayer::new(std::time::Duration::from_secs(30))
```
Applies a 30-second deadline to every request. Streaming RPCs get the same budget.

### 5. Logging Layer

Structured tracing for every request:
- Method name
- Duration (ms)
- gRPC status code
- Request ID

### 6. Request ID Layer

Generates a UUID v4 if `x-request-id` is not present. Propagates through response metadata.

### 7. Metrics Layer

Prometheus metrics:
```
grpc_requests_total{method, status}           # Counter
grpc_request_duration_seconds{method}         # Histogram
```
Also provides DB pool metrics and exposes via the side-channel HTTP server on `:9090/metrics`.

### 8. Rate Limit Layer

Per-IP rate limiting using the cache backend:
- Key format: `ratelimit:{ip}:{method}`
- Configurable limits per method
- Returns `Status::resource_exhausted("Rate limit exceeded")`

### 9. Subscription Guard Layer

Checks if the calling user's company/branch has an active subscription:
- Uses `PgSubscriptionChecker` for DB lookups
- Result cached in memory/Redis
- Guarded methods require active, non-expired subscription
- Returns `Status::permission_denied("Subscription required")`

### 10. Auth Interceptor (Tonic)

The `AuthInterceptor` runs **per-service** (not as a global layer). It:

1. Checks for `authorization` header (Bearer token)
2. If no header → passes request through (public endpoints)
3. Checks token against blacklist (`blacklist:{hash}`)
4. Validates JWT claims
5. Checks user-level blacklist (`blacklist_user:{user_id}` — for password changes)
6. Injects metadata:
   - `x-user-id` → authenticated user's ULID
   - `x-user-role` → `"user"`, `"admin"`, or `"super_admin"`

```rust
impl Interceptor for AuthInterceptor {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        // No auth header → pass through (public endpoint)
        let token = match request.metadata().get("authorization") {
            Some(value) => /* extract Bearer token */,
            None => return Ok(request),
        };

        // Check blacklist + validate + inject
        // ...
    }
}
```

### Extracting Auth in Handlers

```rust
use crate::internal::interceptors::auth::{require_auth, require_admin};

// Any authenticated user
let (user_id, role) = require_auth(&request)?;

// Admin only
let (user_id, role) = require_admin(&request)?;
```

## Side-Channel Servers

Besides the main gRPC server, two side-channel servers run:

| Port | Purpose | Path |
|---|---|---|
| `9090` | Prometheus metrics | `/metrics` |
| `9090` | Health check | `/health` |
| `9091` | WebSocket notifications | `ws://` |
