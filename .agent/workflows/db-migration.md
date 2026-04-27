---
description: Add a new forward-only SQL migration
---

# /db-migration

Adds a new forward-only PostgreSQL migration. Usage: `/db-migration <description>`

## Steps

### 1. Find Next Version Number

Read `migrations/` directory and find the highest existing migration number. New migration = N+1.

### 2. Create Migration File

Create `migrations/NNN_<description>.sql`:

```sql
-- NNN_<description>.sql

CREATE TABLE IF NOT EXISTS <table_name> (
    id TEXT PRIMARY KEY,
    -- ... columns
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_<table>_<column> ON <table_name>(<column>);
```

### 3. Verify

// turbo
Run `cargo check` from `/Users/sino/Documents/GitHub/anachak_rust`.

### Important Notes

- Migrations are **forward-only** — no rollback
- Each migration runs **exactly once** (tracked by SQLx migrator)
- Migrations run **on startup** before serving requests
- Keep migrations **idempotent** (`IF NOT EXISTS`, `ON CONFLICT DO NOTHING`)
- **Never modify** a migration after it has been applied to any environment
- Use `TIMESTAMPTZ` not `TIMESTAMP` for timezone-aware dates
- Use `TEXT` for IDs (ULIDs are strings)
- Use `BIGINT` for monetary amounts (cents/smallest unit)
