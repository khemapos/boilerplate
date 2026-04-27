# Database Patterns

## Connection Pool

The application uses **SQLx** with a PostgreSQL connection pool (`PgPool`), initialized in `internal/config/database.rs`.

```rust
// internal/config/database.rs
pub async fn init_db(config: &AppConfig) -> PgPool {
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&config.database_url)
        .await
        .expect("Failed to create database pool");

    // Run migrations
    run_migrations(&pool).await;

    pool
}
```

The pool is created once and shared across all modules via `&PgPool` references (pool clone is cheap — `Arc`-backed).

## Migrations

### Location & Naming

```
migrations/
├── 001_initial_schema.sql
├── 002_seed_business_types.sql
├── 003_cascade_owner_delete.sql
├── 004_payment_idempotency.sql
└── 005_cascade_subscriptions_payments.sql
```

### Rules

1. **Forward-only** — No rollback/down migrations
2. **Sequential numbering** — `NNN_description.sql`
3. **Idempotent** — Use `IF NOT EXISTS`, `ON CONFLICT DO NOTHING`
4. **Never modify** applied migrations — create a new one instead
5. **Run on startup** — migrations execute automatically via SQLx migrator

### Creating a New Migration

```sql
-- migrations/006_add_invoice_table.sql

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    amount BIGINT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_invoices_company ON invoices(company_id);
```

## Schema Conventions

### Table Design

| Convention | Example |
|---|---|
| Table names | `snake_case`, plural (`auth_users`, `payments`) |
| Primary key | `id TEXT` (ULID string) |
| Foreign keys | `<entity>_id TEXT REFERENCES <table>(id)` |
| Timestamps | `TIMESTAMPTZ NOT NULL DEFAULT NOW()` |
| Soft-delete | Not used — hard deletes with CASCADE |
| Status fields | `TEXT NOT NULL DEFAULT '<status>'` |
| JSON columns | `JSONB DEFAULT '[]'::jsonb` |
| Amounts | `BIGINT` (cents for USD, whole units for KHR) |

### Standard Columns

Every table should have:
```sql
id TEXT PRIMARY KEY,
...
created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
```

### ID Generation

IDs are generated in Rust at the **service layer** (not the database):

```rust
use ulid::Ulid;

let id = Ulid::new().to_string();
// e.g., "01HXYZ1234ABCDEF5678GHIJ90"
```

### Cascading Deletes

Foreign keys use `ON DELETE CASCADE` for owned entities:
```sql
branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
```

## Query Patterns

### Find by ID (required)

```rust
pub async fn find_by_id(&self, id: &str) -> AppResult<MyModel> {
    sqlx::query_as::<_, MyModel>("SELECT * FROM my_table WHERE id = $1")
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| AppError::NotFound("Resource not found".into()))
}
```

### Find by ID (optional)

```rust
pub async fn find_optional(&self, id: &str) -> AppResult<Option<MyModel>> {
    sqlx::query_as::<_, MyModel>("SELECT * FROM my_table WHERE id = $1")
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::from)
}
```

### Insert

```rust
pub async fn insert(&self, model: &MyModel) -> AppResult<()> {
    sqlx::query(
        r#"INSERT INTO my_table (id, name, created_at, updated_at)
           VALUES ($1,$2,$3,$4)"#,
    )
    .bind(&model.id)
    .bind(&model.name)
    .bind(model.created_at)
    .bind(model.updated_at)
    .execute(&self.pool)
    .await
    .map_err(AppError::from)?;
    Ok(())
}
```

### Update with RETURNING

```rust
pub async fn update_status(&self, id: &str, status: &str) -> AppResult<MyModel> {
    sqlx::query_as::<_, MyModel>(
        "UPDATE my_table SET status = $2, updated_at = NOW() WHERE id = $1 RETURNING *"
    )
    .bind(id)
    .bind(status)
    .fetch_optional(&self.pool)
    .await
    .map_err(AppError::from)?
    .ok_or_else(|| AppError::NotFound("Resource not found".into()))
}
```

### Paginated List

```rust
pub async fn find_all(
    &self,
    company_id: &str,
    page: i64,
    page_size: i64,
) -> AppResult<(Vec<MyModel>, i64)> {
    let offset = page * page_size;

    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM my_table WHERE company_id = $1")
        .bind(company_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::from)?;

    let items = sqlx::query_as::<_, MyModel>(
        "SELECT * FROM my_table WHERE company_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3"
    )
    .bind(company_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(&self.pool)
    .await
    .map_err(AppError::from)?;

    Ok((items, total.0))
}
```

### Dynamic Updates

```rust
// Using SqlParam trait for dynamic field updates
pub async fn update_user(
    &self,
    id: &str,
    fields: Vec<(&str, Box<dyn SqlParam>)>,
) -> AppResult<u64> {
    let mut sets = Vec::new();
    let mut idx = 1;
    for (field, _) in &fields {
        idx += 1;
        sets.push(format!("{} = ${}", field, idx));
    }
    let sql = format!("UPDATE my_table SET {} WHERE id = $1", sets.join(", "));
    let mut query = sqlx::query(&sql).bind(id);
    for (_, val) in fields {
        query = val.bind_to(query);
    }
    let result = query.execute(&self.pool).await.map_err(AppError::from)?;
    Ok(result.rows_affected())
}
```

### Batch Operations with ANY

```rust
pub async fn find_by_ids(&self, ids: &[&str]) -> AppResult<Vec<MyModel>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let ids_owned: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
    sqlx::query_as::<_, MyModel>("SELECT * FROM my_table WHERE id = ANY($1)")
        .bind(&ids_owned)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::from)
}
```

### Fire-and-Forget Operations

For non-critical writes (audit logs, activity tracking):

```rust
pub async fn insert_audit(&self, user_id: &str, action: &str) {
    let _ = sqlx::query(
        "INSERT INTO audit_logs (id, user_id, action, created_at) VALUES ($1,$2,$3,$4)"
    )
    .bind(Ulid::new().to_string())
    .bind(user_id)
    .bind(action)
    .bind(Utc::now())
    .execute(&self.pool)
    .await;
}
```

## Error Mapping

SQLx errors are automatically mapped via `From<sqlx::Error>`:

| SQLx Error | AppError | gRPC Status |
|---|---|---|
| `RowNotFound` | `NotFound` | `NOT_FOUND` |
| DB code `23505` | `AlreadyExists` | `ALREADY_EXISTS` |
| DB code `23503` | `FailedPrecondition` | `FAILED_PRECONDITION` |
| Other | `Internal` | `INTERNAL` |
