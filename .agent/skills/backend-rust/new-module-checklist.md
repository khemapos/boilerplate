# New Module Checklist

Step-by-step guide for adding a new domain module to the Anachak Rust backend.

Replace `<module>` with the module name (e.g., `invoice`, `product`, `inventory`).

---

## 1. Create Proto Definition

Create `proto/<module>.proto`:

```protobuf
syntax = "proto3";
package anachak.<module>.v1;

import "google/protobuf/timestamp.proto";

service <Module>Service {
  rpc Create<Entity>(Create<Entity>Request) returns (Create<Entity>Response);
  rpc Get<Entity>(Get<Entity>Request) returns (Get<Entity>Response);
  rpc List<Entity>s(List<Entity>sRequest) returns (List<Entity>sResponse);
  rpc Update<Entity>(Update<Entity>Request) returns (Update<Entity>Response);
  rpc Delete<Entity>(Delete<Entity>Request) returns (Delete<Entity>Response);
}

message <Entity>Info {
  string id = 1;
  // ... fields
  google.protobuf.Timestamp created_at = 10;
  google.protobuf.Timestamp updated_at = 11;
}

message Create<Entity>Request { /* fields */ }
message Create<Entity>Response {
  <Entity>Info <entity> = 1;
  string message = 2;
}
// ... repeat for each RPC
```

## 2. Register Proto in build.rs

Add the new proto file to the `protos` array in `build.rs`:

```rust
let protos = [
    // ... existing protos
    "proto/<module>.proto",
];
```

## 3. Add Proto Re-export

In `internal/startup/proto.rs`, add:

```rust
pub mod proto_<module> {
    tonic::include_proto!("anachak.<module>.v1");
}
```

## 4. Create SQL Migration

Create `migrations/NNN_create_<module>_table.sql`:

```sql
CREATE TABLE IF NOT EXISTS <entities> (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    -- ... domain fields
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_<entities>_company ON <entities>(company_id);
```

## 5. Create Module Files

### `internal/modules/<module>/mod.rs`

```rust
pub mod <module>;
pub mod <module>_repo;
pub mod <module>_service;
```

### `internal/modules/<module>/<module>.rs`

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct <Entity>Model {
    pub id: String,
    pub company_id: String,
    // ... fields
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

### `internal/modules/<module>/<module>_repo.rs`

```rust
use sqlx::PgPool;
use super::<module>::<Entity>Model;
use crate::internal::utils::error::{AppError, AppResult};

pub struct <Module>Repo {
    pool: PgPool,
}

impl <Module>Repo {
    pub fn new(pool: &PgPool) -> Self {
        Self { pool: pool.clone() }
    }

    pub async fn find_by_id(&self, id: &str) -> AppResult<<Entity>Model> {
        sqlx::query_as::<_, <Entity>Model>("SELECT * FROM <entities> WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::from)?
            .ok_or_else(|| AppError::NotFound("<Entity> not found".into()))
    }

    pub async fn insert(&self, model: &<Entity>Model) -> AppResult<()> {
        sqlx::query(r#"INSERT INTO <entities> (id, company_id, created_at, updated_at)
               VALUES ($1,$2,$3,$4)"#)
        .bind(&model.id)
        .bind(&model.company_id)
        .bind(model.created_at)
        .bind(model.updated_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::from)?;
        Ok(())
    }

    pub fn pool(&self) -> &PgPool { &self.pool }
}
```

### `internal/modules/<module>/<module>_service.rs`

```rust
use tonic::{Request, Response, Status};
use ulid::Ulid;
use chrono::Utc;

use crate::internal::interceptors::auth::require_auth;
use crate::internal::utils::error::AppError;
use crate::internal::utils::validate::Validator;
use crate::internal::utils::proto_convert::to_proto_ts;

use super::<module>::<Entity>Model;
use super::<module>_repo::<Module>Repo;
use crate::internal::startup::proto::proto_<module>::<module>_service_server::<Module>Service;
use crate::internal::startup::proto::proto_<module>::*;

fn entity_to_proto(e: &<Entity>Model) -> <Entity>Info {
    <Entity>Info {
        id: e.id.clone(),
        created_at: to_proto_ts(e.created_at),
        updated_at: to_proto_ts(e.updated_at),
    }
}

pub struct <Module>ServiceImpl {
    repo: <Module>Repo,
}

impl <Module>ServiceImpl {
    pub fn new(pool: &sqlx::PgPool) -> Self {
        Self { repo: <Module>Repo::new(pool) }
    }
}

#[tonic::async_trait]
impl <Module>Service for <Module>ServiceImpl {
    async fn get_<entity>(
        &self,
        request: Request<Get<Entity>Request>,
    ) -> Result<Response<Get<Entity>Response>, Status> {
        require_auth(&request)?;
        let req = request.into_inner();
        Validator::new().required("id", &req.id).check()?;
        let entity = self.repo.find_by_id(&req.id).await.map_err(Status::from)?;
        Ok(Response::new(Get<Entity>Response {
            <entity>: Some(entity_to_proto(&entity)),
        }))
    }
}
```

## 6. Register Module in `internal/modules/mod.rs`

```rust
pub mod <module>;
```

## 7. Wire in Startup

Edit `internal/startup/mod.rs`:

```rust
// 1. Add imports
use crate::internal::modules::<module>::<module>_service::<Module>ServiceImpl;
use proto::proto_<module>::<module>_service_server::<Module>ServiceServer;

// 2. Create service instance (after database init)
let <module>_service = <Module>ServiceImpl::new(&database);

// 3. Register health check
health_reporter
    .set_serving::<<Module>ServiceServer<<Module>ServiceImpl>>()
    .await;

// 4. Add to gRPC server
.add_service(<Module>ServiceServer::with_interceptor(
    <module>_service,
    interceptor.clone(),
))
```

## 8. Verify

```bash
cargo check     # Compile check
cargo clippy    # Lint
cargo test      # Run tests
```
