# Module Anatomy

Every backend module follows the **Repository-Service** pattern with 4 files.

## File Structure

```
internal/modules/<module>/
├── <module>.rs            # Domain layer: types, constants, models
├── <module>_repo.rs       # Data layer: PostgreSQL CRUD operations
├── <module>_service.rs    # Business layer: gRPC handlers (implements proto trait)
└── mod.rs                 # Module re-exports
```

## 1. Domain File — `<module>.rs`

Defines the module's domain — types, constants, and SQLx models.

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ── Status constants ──────────────────────────────────────────
pub const PAYMENT_PENDING: &str = "pending";
pub const PAYMENT_COMPLETED: &str = "completed";
pub const PAYMENT_FAILED: &str = "failed";
pub const PAYMENT_EXPIRED: &str = "expired";
pub const PAYMENT_CANCELLED: &str = "cancelled";

// ── Domain models ─────────────────────────────────────────────
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct PaymentModel {
    pub id: String,           // ULID
    pub branch_id: String,
    pub company_id: String,
    pub status: String,
    pub amount: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### Conventions:
- Models: `#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]`
- Suffix: `<Type>Model` (e.g., `PaymentModel`, `AuthUserModel`)
- IDs: Always `String`, generated via `Ulid::new().to_string()`
- Timestamps: `DateTime<Utc>` (chrono)
- Optional fields: `Option<String>`, `Option<DateTime<Utc>>`
- JSONB fields: `sqlx::types::Json<T>` or `Option<sqlx::types::Json<T>>`
- Status values: plain string constants, not enums

---

## 2. Repository File — `<module>_repo.rs`

Handles all PostgreSQL data access. Pure CRUD — no business logic.

```rust
use sqlx::PgPool;
use ulid::Ulid;

use super::billing::PaymentModel;
use crate::internal::utils::error::{AppError, AppResult};

/// Pure data-access layer for the billing module.
/// No gRPC types, no business logic — just PostgreSQL CRUD.
pub struct BillingRepo {
    pool: PgPool,
}

impl BillingRepo {
    pub fn new(pool: &PgPool) -> Self {
        Self { pool: pool.clone() }
    }

    pub async fn find_payment_by_id(&self, id: &str) -> AppResult<PaymentModel> {
        sqlx::query_as::<_, PaymentModel>("SELECT * FROM payments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)?
            .ok_or_else(|| AppError::NotFound("Payment not found".into()))
    }

    pub async fn insert_payment(&self, p: &PaymentModel) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO payments (id, branch_id, company_id, status, amount, created_at, updated_at)
               VALUES ($1,$2,$3,$4,$5,$6,$7)"#,
        )
        .bind(&p.id)
        .bind(&p.branch_id)
        .bind(&p.company_id)
        .bind(&p.status)
        .bind(p.amount)
        .bind(p.created_at)
        .bind(p.updated_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(())
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}
```

### Conventions:
- Struct: `<Module>Repo` with private `pool: PgPool`
- Constructor: `pub fn new(pool: &PgPool) -> Self` (clones the pool)
- **Not found → `AppError::NotFound`** (uses `fetch_optional` + `ok_or_else`)
- Optional results: return `AppResult<Option<T>>`
- Required results: return `AppResult<T>` with `NotFound` error
- Auto-generate ID with `Ulid::new().to_string()` in the service layer
- Use `sqlx::query_as::<_, T>(sql)` for SELECT, `sqlx::query(sql)` for INSERT/UPDATE/DELETE
- Expose `pub fn pool(&self) -> &PgPool` for cross-module repo creation
- Fire-and-forget operations: `let _ = sqlx::query(...).execute(...).await;`

---

## 3. Service File — `<module>_service.rs`

Implements the gRPC server trait. Contains all business logic.

```rust
use std::sync::Arc;
use tonic::{Request, Response, Status};
use ulid::Ulid;

use crate::internal::interceptors::auth::{require_auth, require_admin};
use crate::internal::utils::error::AppError;
use crate::internal::utils::validate::Validator;

use super::billing::PaymentModel;
use super::billing_repo::BillingRepo;
use crate::internal::startup::proto::proto_billing::billing_service_server::BillingService;
use crate::internal::startup::proto::proto_billing::*;

// ── Helpers ─────────────────────────────────────────────────────

use crate::internal::utils::proto_convert::to_proto_ts;

fn payment_to_proto(p: &PaymentModel) -> PaymentInfo {
    PaymentInfo {
        id: p.id.clone(),
        status: p.status.clone(),
        created_at: to_proto_ts(p.created_at),
        // ...
    }
}

// ── Service ─────────────────────────────────────────────────────

pub struct BillingServiceImpl {
    repo: BillingRepo,
    // ... other dependencies
}

impl BillingServiceImpl {
    pub fn new(pool: &sqlx::PgPool, /* deps */) -> Self {
        Self {
            repo: BillingRepo::new(pool),
            // ...
        }
    }
}

#[tonic::async_trait]
impl BillingService for BillingServiceImpl {
    async fn get_payment(
        &self,
        request: Request<GetPaymentRequest>,
    ) -> Result<Response<GetPaymentResponse>, Status> {
        // 1. Auth check
        require_auth(&request)?;
        let req = request.into_inner();

        // 2. Validate input
        Validator::new()
            .required("paymentId", &req.payment_id)
            .check()?;

        // 3. Call repository
        let payment = self
            .repo
            .find_payment_by_id(&req.payment_id)
            .await
            .map_err(Status::from)?;

        // 4. Convert to proto and return
        Ok(Response::new(GetPaymentResponse {
            payment: Some(payment_to_proto(&payment)),
        }))
    }
}
```

### Conventions:
- Struct name: `<Module>ServiceImpl`
- Constructor creates repos internally: `BillingRepo::new(pool)` — pool is shared via `&PgPool`
- Uses `#[tonic::async_trait]` to implement the proto-generated trait
- Proto imports follow pattern: `use crate::internal::startup::proto::proto_<module>::*;`
- RPC handler pattern:
  1. **Auth** — `require_auth(&request)?` or `require_admin(&request)?`
  2. **Extract** — `let req = request.into_inner();`
  3. **Validate** — `Validator::new().required(...).check()?`
  4. **Execute** — Call repo/business logic
  5. **Handle errors** — `AppError` auto-converts to `Status` via `From` impl
  6. **Convert** — Domain model → proto via `xxx_to_proto()` helper function
- Helper functions are module-level `fn`, not methods on the service
- Events emitted via `tokio::spawn` (fire-and-forget, never blocks RPC)
- Shared dependencies: `Arc<T>` for anything used across services

---

## 4. Module Registry — `mod.rs`

```rust
pub mod billing;           // types
pub mod billing_repo;      // data access
pub mod billing_service;   // gRPC handlers
```

---

## Registration Flow

In `internal/startup/mod.rs`, each module is wired:

```rust
// 1. Create service with pool reference
let billing_service = BillingServiceImpl::new(
    &database,
    event_bus.clone(),
    bakong_client,
    // ... config values
);

// 2. Register with interceptor
.add_service(BillingServiceServer::with_interceptor(
    billing_service,
    interceptor.clone(),
))
```

All wiring happens in `internal/startup/mod.rs` — the single composition root.

---

## Cross-Module Dependencies

Modules can create **other modules' repos** from the shared pool:

```rust
// billing_service.rs creates cross-module repos
pub struct BillingServiceImpl {
    repo: BillingRepo,
    sub_repo: SubscriptionRepo,      // cross-module
    company_repo: CompanyRepo,       // cross-module
    coupon_repo: CouponRepo,         // cross-module
    bt_repo: BusinessTypeRepo,       // cross-module
}

impl BillingServiceImpl {
    pub fn new(pool: &sqlx::PgPool, /* ... */) -> Self {
        Self {
            repo: BillingRepo::new(pool),
            sub_repo: SubscriptionRepo::new(pool),      // same pool
            company_repo: CompanyRepo::new(pool),
            coupon_repo: CouponRepo::new(pool),
            bt_repo: BusinessTypeRepo::new(pool),
            // ...
        }
    }
}
```

This works because all repos hold a **clone of the `PgPool`** (which is just an `Arc` internally).
