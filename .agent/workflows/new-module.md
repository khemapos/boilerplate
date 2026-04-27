---
description: Scaffold a new backend module with proto, Rust service, repo, and gRPC registration
---

# /new-module

Creates a full module from scratch. Usage: `/new-module <module-name>`

Replace `<module>` with the module name (e.g., `invoice`, `product`, `inventory`).

## Steps

### 1. Create Proto Definition

Create `proto/<module>.proto` with:
- Package declaration: `anachak.<module>.v1`
- `import "google/protobuf/timestamp.proto"`
- Basic CRUD RPCs
- Request/Response message types with `<Entity>Info` shared message

### 2. Register in build.rs

Add `"proto/<module>.proto"` to the `protos` array in `build.rs`.

### 3. Add Proto Re-export

Add module to `internal/startup/proto.rs`:
```rust
pub mod proto_<module> {
    tonic::include_proto!("anachak.<module>.v1");
}
```

### 4. Create SQL Migration

Create `migrations/NNN_create_<module>.sql` with table definition following schema conventions (TEXT id, TIMESTAMPTZ timestamps, CASCADE FKs).

### 5. Create Rust Module Files

Create `internal/modules/<module>/mod.rs`:
- Re-exports: `<module>.rs`, `<module>_repo.rs`, `<module>_service.rs`

Create `internal/modules/<module>/<module>.rs`:
- Domain struct types with `sqlx::FromRow`, `Serialize`, `Deserialize`
- Status constants if applicable

Create `internal/modules/<module>/<module>_repo.rs`:
- `<Module>Repo` struct with `pool: PgPool`
- `new(pool: &PgPool)` constructor
- CRUD methods returning `AppResult<T>`
- `pool()` accessor

Create `internal/modules/<module>/<module>_service.rs`:
- `<Module>ServiceImpl` struct with repo + dependencies
- `new(pool: &sqlx::PgPool, ...)` constructor
- `#[tonic::async_trait] impl <Module>Service` with handlers
- Helper `fn entity_to_proto()` converter

### 6. Register Module

Update `internal/modules/mod.rs`:
- Add `pub mod <module>;`

### 7. Wire in Startup

Update `internal/startup/mod.rs`:
- Import service + server types
- Create `<Module>ServiceImpl::new(&database, ...)`
- Add `health_reporter.set_serving::<...>().await;`
- Add `.add_service(<Module>ServiceServer::with_interceptor(...))`

### 8. Verify

// turbo
Run `cargo check` from `/Users/sino/Documents/GitHub/anachak_rust` to verify compilation.

// turbo
Run `cargo clippy -- -D warnings` from `/Users/sino/Documents/GitHub/anachak_rust` to lint.
