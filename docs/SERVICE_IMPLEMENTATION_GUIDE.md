# Service Implementation Guide

This guide explains the **AuthService implementation pattern** used in the Anachak boilerplate. Follow this pattern when implementing the remaining 10 services.

## Table of Contents
1. [Architecture Overview](#architecture-overview)
2. [Module Structure](#module-structure)
3. [Implementation Steps](#implementation-steps)
4. [Code Patterns](#code-patterns)
5. [Best Practices](#best-practices)
6. [Testing Strategy](#testing-strategy)

---

## Architecture Overview

### Three-Layer Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                    gRPC Service Layer                        │
│  (auth_service.rs - Business logic, validation, events)     │
└──────────────────────┬──────────────────────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────────────────────┐
│                   Repository Layer                           │
│  (auth_repo.rs - Pure database operations, no business logic)│
└──────────────────────┬──────────────────────────────────────┘
                       │
                       ▼
┌─────────────────────────────────────────────────────────────┐
│                    Domain Models                             │
│  (auth.rs - Database models, structs, types)                │
└─────────────────────────────────────────────────────────────┘
```

### Key Principles

1. **Separation of Concerns**: Service layer handles business logic, repository handles data access
2. **No gRPC Types in Repository**: Repository uses domain models only
3. **Error Handling**: Use `AppError` → `Status` conversion
4. **Event-Driven**: Emit events for important actions
5. **Async Operations**: Use `tokio::spawn` for non-blocking tasks
6. **Caching**: Cache frequently accessed data
7. **Audit Trail**: Log important actions

---

## Module Structure

### Directory Layout

```
internal/modules/{service}/
├── mod.rs                  # Module exports
├── {service}.rs            # Domain models (database structs)
├── {service}_repo.rs       # Repository (database operations)
└── {service}_service.rs    # gRPC service implementation
```

### Example: AuthService

```
internal/modules/auth/
├── mod.rs                  # Exports auth, auth_repo, auth_service
├── auth.rs                 # AuthUserModel, SessionModel, OtpRecord
├── auth_repo.rs            # AuthRepo with CRUD operations
└── auth_service.rs         # AuthServiceImpl with 34 RPCs
```

---

## Implementation Steps

### Step 1: Define Domain Models (`{service}.rs`)

Create database models using `sqlx::FromRow`:

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Database model for a company
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct CompanyModel {
    pub id: String,                    // ULID
    pub name: String,
    pub business_type_id: String,
    pub owner_id: String,
    pub subscription_id: Option<String>,
    pub settings: sqlx::types::Json<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,  // Soft delete
}
```

**Key Points:**
- Use `String` for IDs (ULID format)
- Use `DateTime<Utc>` for timestamps
- Use `sqlx::types::Json<T>` for JSON columns
- Include `deleted_at` for soft deletes
- Derive `Debug`, `Serialize`, `Deserialize`, `sqlx::FromRow`

### Step 2: Create Repository (`{service}_repo.rs`)

Implement pure database operations:

```rust
use sqlx::PgPool;
use super::{CompanyModel};
use crate::internal::utils::error::{AppError, AppResult};

pub struct CompanyRepo {
    pool: PgPool,
}

impl CompanyRepo {
    pub fn new(pool: &PgPool) -> Self {
        Self { pool: pool.clone() }
    }

    // ─── CRUD Operations ─────────────────────────────────────

    pub async fn find_by_id(&self, id: &str) -> AppResult<CompanyModel> {
        sqlx::query_as::<_, CompanyModel>(
            "SELECT * FROM companies WHERE id = $1 AND deleted_at IS NULL"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| AppError::NotFound("Company not found".into()))
    }

    pub async fn insert(&self, company: &CompanyModel) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO companies 
               (id, name, business_type_id, owner_id, subscription_id, 
                settings, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)"#
        )
        .bind(&company.id)
        .bind(&company.name)
        .bind(&company.business_type_id)
        .bind(&company.owner_id)
        .bind(&company.subscription_id)
        .bind(&company.settings)
        .bind(company.created_at)
        .bind(company.updated_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(())
    }

    pub async fn update(&self, id: &str, name: &str) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE companies SET name = $2, updated_at = NOW() WHERE id = $1"
        )
        .bind(id)
        .bind(name)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn soft_delete(&self, id: &str) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE companies SET deleted_at = NOW() WHERE id = $1"
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(result.rows_affected())
    }

    pub async fn list_by_owner(
        &self, 
        owner_id: &str,
        limit: i64,
        offset: i64
    ) -> AppResult<Vec<CompanyModel>> {
        sqlx::query_as::<_, CompanyModel>(
            r#"SELECT * FROM companies 
               WHERE owner_id = $1 AND deleted_at IS NULL
               ORDER BY created_at DESC
               LIMIT $2 OFFSET $3"#
        )
        .bind(owner_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::from)
    }
}
```

**Repository Best Practices:**
- ✅ Use prepared statements (prevents SQL injection)
- ✅ Return `AppResult<T>` for error handling
- ✅ Use `fetch_optional()` for single results
- ✅ Use `fetch_all()` for multiple results
- ✅ Include soft delete checks in queries
- ✅ Add pagination (LIMIT/OFFSET)
- ✅ Use transactions for multi-table operations

### Step 3: Implement gRPC Service (`{service}_service.rs`)

Create the service implementation:

```rust
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::info;
use ulid::Ulid;
use chrono::Utc;

use crate::internal::interceptors::auth::require_auth;
use crate::internal::utils::cache_trait::CacheBackend;
use crate::internal::utils::error::AppError;
use crate::internal::utils::eventbus::EventBus;
use crate::internal::utils::validate::Validator;

use super::{CompanyModel};
use super::company_repo::CompanyRepo;
use crate::internal::startup::proto::proto_company::company_service_server::CompanyService;
use crate::internal::startup::proto::proto_company::*;

pub struct CompanyServiceImpl {
    repo: CompanyRepo,
    cache: Arc<dyn CacheBackend>,
    event_bus: Arc<EventBus>,
}

impl CompanyServiceImpl {
    pub fn new(
        pool: &sqlx::PgPool,
        cache: Arc<dyn CacheBackend>,
        event_bus: Arc<EventBus>,
    ) -> Self {
        Self {
            repo: CompanyRepo::new(pool),
            cache,
            event_bus,
        }
    }
}

// ─── Helper Functions ────────────────────────────────────────

fn model_to_proto(model: &CompanyModel) -> Company {
    Company {
        id: model.id.clone(),
        name: model.name.clone(),
        business_type_id: model.business_type_id.clone(),
        owner_id: model.owner_id.clone(),
        created_at: Some(crate::internal::utils::proto_convert::to_proto_ts(model.created_at)),
        updated_at: Some(crate::internal::utils::proto_convert::to_proto_ts(model.updated_at)),
    }
}

// ─── gRPC Service Implementation ─────────────────────────────

#[tonic::async_trait]
impl CompanyService for CompanyServiceImpl {
    async fn create_company(
        &self,
        request: Request<CreateCompanyRequest>,
    ) -> Result<Response<CreateCompanyResponse>, Status> {
        // 1. Extract user context from JWT
        let claims = require_auth(&request)?;
        let user_id = &claims.sub;

        // 2. Validate request
        let req = request.into_inner();
        Validator::new()
            .required("name", &req.name)
            .min_len("name", &req.name, 1)
            .max_len("name", &req.name, 255)
            .required("business_type_id", &req.business_type_id)
            .check()?;

        // 3. Create domain model
        let now = Utc::now();
        let id = Ulid::new().to_string();
        
        let company = CompanyModel {
            id: id.clone(),
            name: req.name.clone(),
            business_type_id: req.business_type_id,
            owner_id: user_id.clone(),
            subscription_id: None,
            settings: sqlx::types::Json(serde_json::json!({})),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        // 4. Save to database
        self.repo.insert(&company).await?;

        // 5. Emit event (non-blocking)
        let bus = self.event_bus.clone();
        let event_data = serde_json::json!({
            "company_id": id,
            "name": req.name,
            "owner_id": user_id
        });
        tokio::spawn(async move {
            bus.emit("company.created", event_data).await;
        });

        // 6. Log and return
        info!(company_id = %id, user_id = %user_id, "Company created");

        Ok(Response::new(CreateCompanyResponse {
            company: Some(model_to_proto(&company)),
            message: "Company created successfully".to_string(),
        }))
    }

    async fn get_company(
        &self,
        request: Request<GetCompanyRequest>,
    ) -> Result<Response<GetCompanyResponse>, Status> {
        let claims = require_auth(&request)?;
        let req = request.into_inner();

        // Check cache first
        let cache_key = format!("company:{}", req.id);
        if let Some(cached) = self.cache.get::<CompanyModel>(&cache_key).await {
            return Ok(Response::new(GetCompanyResponse {
                company: Some(model_to_proto(&cached)),
            }));
        }

        // Fetch from database
        let company = self.repo.find_by_id(&req.id).await?;

        // Verify access (owner or member)
        if company.owner_id != claims.sub {
            // TODO: Check if user is a member
            return Err(Status::permission_denied("Access denied"));
        }

        // Cache for 5 minutes
        self.cache.set(&cache_key, &company, std::time::Duration::from_secs(300)).await;

        Ok(Response::new(GetCompanyResponse {
            company: Some(model_to_proto(&company)),
        }))
    }

    // ... implement remaining RPCs following the same pattern
}
```

**Service Implementation Best Practices:**
- ✅ Extract JWT claims using `require_auth()` or `require_admin()`
- ✅ Validate all inputs using `Validator`
- ✅ Use ULID for new IDs: `Ulid::new().to_string()`
- ✅ Check cache before database queries
- ✅ Emit events using `tokio::spawn` (non-blocking)
- ✅ Log important actions with `tracing::info!`
- ✅ Convert domain models to proto messages
- ✅ Return proper gRPC Status codes

### Step 4: Register Module (`mod.rs`)

```rust
#[allow(clippy::module_inception)]
pub mod company;
pub mod company_repo;
pub mod company_service;
```

### Step 5: Update Startup Configuration

**Update `internal/modules/mod.rs`:**
```rust
pub mod auth;
pub mod company;  // Add new module
```

**Update `internal/startup/proto.rs`:**
```rust
pub mod proto_auth {
    tonic::include_proto!("auth");
}

pub mod proto_company {
    tonic::include_proto!("company");
}
```

**Update `internal/startup/mod.rs`:**
```rust
use crate::internal::modules::company::company_service::CompanyServiceImpl;
use proto::proto_company::company_service_server::CompanyServiceServer;

// In the run() function, after creating auth_service:
let company_service = CompanyServiceImpl::new(&database, cache.clone(), event_bus.clone());

// In the server builder:
.add_service(CompanyServiceServer::new(company_service))
```

---

## Code Patterns

### Pattern 1: Authentication & Authorization

```rust
// Require authenticated user
let claims = require_auth(&request)?;
let user_id = &claims.sub;
let role = &claims.role;

// Require admin role
let claims = require_admin(&request)?;

// Extract metadata
let user_agent = request.metadata()
    .get("user-agent")
    .and_then(|v| v.to_str().ok())
    .unwrap_or("unknown");

let ip = request.remote_addr()
    .map(|a| a.ip().to_string())
    .unwrap_or_else(|| "unknown".to_string());
```

### Pattern 2: Input Validation

```rust
use crate::internal::utils::validate::Validator;

Validator::new()
    .required("field_name", &value)
    .min_len("field_name", &value, 3)
    .max_len("field_name", &value, 100)
    .email("email", &email)
    .check()?;  // Returns Status error if validation fails
```

### Pattern 3: Error Handling

```rust
// Repository returns AppResult
pub async fn find_by_id(&self, id: &str) -> AppResult<Model> {
    sqlx::query_as::<_, Model>("SELECT * FROM table WHERE id = $1")
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)?  // Convert sqlx error
        .ok_or_else(|| AppError::NotFound("Not found".into()))
}

// Service converts AppError to Status
let result = self.repo.find_by_id(&id).await?;  // ? converts to Status
```

### Pattern 4: Caching

```rust
// Check cache first
let cache_key = format!("entity:{}", id);
if let Some(cached) = self.cache.get::<Model>(&cache_key).await {
    return Ok(Response::new(response));
}

// Fetch from database
let entity = self.repo.find_by_id(&id).await?;

// Cache for 5 minutes
self.cache.set(&cache_key, &entity, Duration::from_secs(300)).await;
```

### Pattern 5: Event Emission

```rust
// Emit event asynchronously (non-blocking)
let bus = self.event_bus.clone();
let event_data = serde_json::json!({
    "entity_id": id,
    "action": "created"
});
tokio::spawn(async move {
    bus.emit("entity.created", event_data).await;
});
```

### Pattern 6: Async Operations

```rust
// Send email asynchronously
let notifier = self.notifier.clone();
let email = user.email.clone();
tokio::spawn(async move {
    notifier.send_welcome(&email).await;
});

// Password hashing (CPU-intensive)
let password = req.password.clone();
let hash = tokio::task::spawn_blocking(move || {
    password::hash_password(&password)
})
.await
.map_err(|e| AppError::Internal(format!("Hash failed: {}", e)))?
.map_err(AppError::Internal)?;
```

### Pattern 7: Transactions

```rust
// Multi-table operations
let mut tx = self.pool.begin().await.map_err(AppError::from)?;

sqlx::query("INSERT INTO table1 ...")
    .execute(&mut *tx)
    .await
    .map_err(AppError::from)?;

sqlx::query("INSERT INTO table2 ...")
    .execute(&mut *tx)
    .await
    .map_err(AppError::from)?;

tx.commit().await.map_err(AppError::from)?;
```

---

## Best Practices

### Database

1. **Always use prepared statements** (prevents SQL injection)
2. **Include soft delete checks** in queries: `WHERE deleted_at IS NULL`
3. **Add proper indexes** for foreign keys and frequently queried columns
4. **Use transactions** for multi-table operations
5. **Implement pagination** for list operations (LIMIT/OFFSET)
6. **Use ULID** for IDs (sortable, time-based)

### Error Handling

1. **Use AppError** in repository layer
2. **Convert to Status** in service layer using `?`
3. **Never expose internal errors** to clients
4. **Log errors** with context using `tracing`
5. **Return appropriate Status codes**:
   - `NotFound` → `Status::not_found`
   - `AlreadyExists` → `Status::already_exists`
   - `Unauthorized` → `Status::unauthenticated`
   - `PermissionDenied` → `Status::permission_denied`

### Performance

1. **Cache frequently accessed data** (5-15 minutes TTL)
2. **Use async operations** for I/O-bound tasks
3. **Spawn tasks** for non-blocking operations (events, emails)
4. **Use connection pooling** (already configured)
5. **Add database indexes** for common queries

### Security

1. **Always validate inputs** using Validator
2. **Check authentication** with `require_auth()`
3. **Verify authorization** (ownership, membership)
4. **Hash sensitive data** (passwords, tokens)
5. **Audit important actions** (create, update, delete)
6. **Rate limit** sensitive operations (handled by middleware)

### Testing

1. **Write integration tests** in Ruby (see `scripts/auth.rb`)
2. **Test all RPCs** with valid and invalid inputs
3. **Test error cases** (not found, unauthorized, validation)
4. **Test edge cases** (empty strings, null values, duplicates)
5. **Verify event emission** and side effects

---

## Testing Strategy

### Ruby Integration Tests

Create `scripts/{service}.rb` following the `auth.rb` pattern:

```ruby
#!/usr/bin/env ruby
require 'grpc'
require 'json'
require_relative 'proto/company_services_pb'

# Test configuration
HOST = 'localhost:50050'
stub = Company::CompanyService::Stub.new(HOST, :this_channel_is_insecure)

# Test 1: Create company
def test_create_company(stub, token)
  req = Company::CreateCompanyRequest.new(
    name: 'Test Company',
    business_type_id: 'some-uuid'
  )
  
  metadata = { 'authorization' => "Bearer #{token}" }
  resp = stub.create_company(req, metadata: metadata)
  
  assert resp.company.id.length > 0, "Company ID should not be empty"
  assert_equal 'Test Company', resp.company.name
  
  resp.company.id
end

# Run tests
puts "Running Company Service Tests..."
# ... implement test suite
```

### Test Coverage

For each service, test:
- ✅ All RPCs with valid inputs
- ✅ Authentication (with/without token)
- ✅ Authorization (owner vs non-owner)
- ✅ Input validation (missing fields, invalid formats)
- ✅ Not found errors
- ✅ Duplicate creation
- ✅ Soft delete behavior
- ✅ Pagination
- ✅ Event emission

---

## Summary Checklist

When implementing a new service:

- [ ] Create proto definition (`proto/{service}.proto`)
- [ ] Run `buf generate` to generate code
- [ ] Create database migration (`migrations/00X_{service}.sql`)
- [ ] Run migration: `sqlx migrate run`
- [ ] Create domain models (`internal/modules/{service}/{service}.rs`)
- [ ] Implement repository (`internal/modules/{service}/{service}_repo.rs`)
- [ ] Implement service (`internal/modules/{service}/{service}_service.rs`)
- [ ] Create module exports (`internal/modules/{service}/mod.rs`)
- [ ] Update `internal/modules/mod.rs`
- [ ] Update `internal/startup/proto.rs`
- [ ] Update `internal/startup/mod.rs` (register service)
- [ ] Create test script (`scripts/{service}.rb`)
- [ ] Run tests and verify all assertions pass
- [ ] Update documentation

---

## Next Steps

Now that you understand the pattern, you can:

1. **Start with CompanyService** (highest priority)
2. **Follow this guide step-by-step**
3. **Reference AuthService** for complex examples
4. **Test thoroughly** before moving to the next service

Good luck! 🚀