# Anachak Rust — Agent Rules

## Architecture Rules

1. **Repository-Service pattern is mandatory** — Every module has exactly 4 files: `<module>.rs` (types), `<module>_repo.rs` (data), `<module>_service.rs` (business + gRPC), `mod.rs` (re-exports).
2. **No circular module imports** — Modules access each other's data via creating repos from the shared `PgPool`, never by importing service structs.
3. **Single composition root** — All wiring happens in `internal/startup/mod.rs`. No service creates other services.
4. **Proto is source of truth** — Proto files define the API contract. Rust code implements proto-generated traits.
5. **No REST/HTTP endpoints** — All client-facing APIs are gRPC/gRPC-Web. The HTTP server on `:9090` is only for metrics + health.

## Coding Standards

### Rust

- **Edition 2021**, no nightly features
- **Clippy clean** — `cargo clippy -- -D warnings` must pass
- **No unwrap in production code** — Use `?` operator, `AppError`, or `let _ =` for fire-and-forget
- **No panics in request handlers** — RecoveryLayer catches panics but they indicate bugs
- **Use `Arc<T>`** for shared dependencies, never `Rc<T>` or raw references
- **Use `tokio::spawn`** for fire-and-forget side effects (events, audit logs, notifications)
- **Derive order**: `Debug, Serialize, Deserialize, sqlx::FromRow` (in that order)

### Naming

| Type | Convention | Example |
|---|---|---|
| Module | `snake_case` | `businesstype` |
| Domain struct | `PascalCase` + `Model` suffix | `PaymentModel` |
| Repo struct | `PascalCase` + `Repo` suffix | `BillingRepo` |
| Service struct | `PascalCase` + `ServiceImpl` suffix | `BillingServiceImpl` |
| Proto module | `proto_<module>` | `proto_billing` |
| Table name | `snake_case`, plural | `payments`, `auth_users` |
| ID column | `id TEXT` (ULID string) | `01HXYZ...` |
| FK column | `<entity>_id TEXT` | `company_id` |
| Status field | `TEXT` with string constants | `"pending"`, `"completed"` |

### Error Handling

- Use `AppError` variants, never raw `Status::xxx()`
- Internal errors: log real message, send generic "An internal error occurred" to client
- Use `Validator::new()` builder for input validation
- Map sqlx errors via `AppError::from` (auto-handles 23505, 23503)

### Database

- IDs: `Ulid::new().to_string()` at the service layer
- Timestamps: `chrono::Utc::now()` at the service layer
- Queries: `sqlx::query_as::<_, T>(sql)` for SELECT, `sqlx::query(sql)` for mutations
- Optional results: `fetch_optional` → `AppResult<Option<T>>`
- Required results: `fetch_optional` → `.ok_or_else(|| AppError::NotFound(...))`
- Fire-and-forget: `let _ = sqlx::query(...).execute(...).await;`

### gRPC Handlers

Every handler follows this pattern:
```
1. Auth:     require_auth(&request)? or require_admin(&request)?
2. Extract:  let req = request.into_inner();
3. Validate: Validator::new().required(...).check()?
4. Execute:  self.repo.method().await?
5. Convert:  entity_to_proto(&model)
6. Respond:  Ok(Response::new(XxxResponse { ... }))
```

### Proto Conversions

- `to_proto_ts(datetime)` — `DateTime<Utc>` → `Option<prost_types::Timestamp>`
- `opt_ts(&option_datetime)` — `&Option<DateTime<Utc>>` → `Option<prost_types::Timestamp>`
- Converter functions: module-level `fn entity_to_proto(e: &Model) -> ProtoInfo`

## File Organization

- **Don't add files outside the established structure** — Every new file belongs in `modules/<mod>/`, `interceptors/`, `utils/`, or `startup/`
- **Don't create sub-directories within modules** — Each module is flat (4 files max)
- **Utils are stateless or config-based** — No util should depend on a module
- **Migrations are sequential and forward-only**

## Dependencies

- **Prefer existing utils** before adding new crates
- **Feature-gate optional integrations** (`redis`, `otel`)
- **No blocking I/O** in async contexts — use `tokio::task::block_in_place` if unavoidable
- **Pin dependency versions** in Cargo.toml

## Testing

- Test repository methods with `#[sqlx::test]` for database tests
- Test service logic with mock repos where feasible
- Integration tests go in `scripts/` (Ruby/grpcurl-based)

## Deployment

- **Dockerfile**: Multi-stage build (builder → runtime with `debian:bookworm-slim`)
- **CI**: GitHub Actions — `cargo check`, `clippy`, `test`, Docker build
- **Cloud Run**: Deployed via `gcloud run deploy` with secret env vars from Secret Manager
- **K8s**: Kustomize templates in `k8s/` for self-hosted
