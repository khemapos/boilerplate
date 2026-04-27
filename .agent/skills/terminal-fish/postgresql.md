# PostgreSQL CLI Helpers

Source: `~/.config/fish/conf.d/pg.fish`

A comprehensive PostgreSQL CLI toolkit for rapid database inspection during development. All commands output JSON via `jq` and support dot notation for database targeting.

## Database Switching

```fish
pguse              # Show current active database
pguse anachak_dev  # Switch to anachak_dev (persists via universal variable)
pguse rust_grpc    # Switch to rust_grpc
```

- Default database: `anachak_dev`
- Uses fish universal variable `$PG_DB` — persists across terminal sessions
- All `pg*` commands use `$PG_DB` unless overridden

## Core Commands

### `pg` — Dump Table as JSON

```fish
pg auth_users                    # Dump from active database ($PG_DB)
pg anachak_dev.auth_users        # Explicit database (dot notation)
pg auth_users other_db           # Positional database override
```

Runs: `psql $db -t -A -c "SELECT jsonb_agg(t) FROM $table t;" | jq .`

### `pgl` — Peek at Rows (Limited)

```fish
pgl auth_users                   # First 10 rows
pgl auth_users 5                 # First 5 rows
pgl payments 3                   # First 3 payments
```

### `pgr` — Recent Rows

```fish
pgr auth_users                   # 10 most recent (by created_at)
pgr payments 5                   # 5 most recent payments
```

Orders by `created_at DESC`.

### `pgc` — Count Rows

```fish
pgc auth_users                   # → 42
pgc payments                     # → 156
pgc anachak_dev.subscriptions    # Count from specific db
```

### `pgs` — Schema Inspection

```fish
pgs auth_users                   # Columns, types, nullable, defaults
pgs payments                     # Plus indexes and constraints
```

Shows: column name, data type, nullable flag, default value, and all indexes.

### `pgt` — List Tables

```fish
pgt                              # All tables in $PG_DB
pgt anachak_dev                  # All tables in specific db
```

### `pgdb` — List Databases

```fish
pgdb                             # All databases on localhost
```

### `pgf` — Full-Text Search

```fish
pgf auth_users admin             # Search ALL columns for "admin"
pgf auth_users admin email       # Search only "email" column for "admin"
pgf payments completed status    # Search "status" column for "completed"
```

Uses `ILIKE '%term%'` for case-insensitive matching. Without a column, casts entire row to text: `t::text ILIKE '%term%'`.

### `pgq` — Raw SQL → JSON

```fish
pgq "SELECT * FROM auth_users WHERE role = 'admin'"
pgq "SELECT id, email FROM auth_users LIMIT 5"
```

Wraps your SQL in `SELECT jsonb_agg(t) FROM (...) t` and pipes through `jq`.

### `pgx` — Raw SQL → Plain Output

```fish
pgx "DELETE FROM sessions WHERE expires_at < NOW()"
pgx "UPDATE auth_users SET is_active = true WHERE id = '...'"
pgx "ALTER TABLE payments ADD COLUMN notes TEXT"
```

For DDL/DML that doesn't return JSON. Uses standard `psql` output.

### `pgw` — Live Watch

```fish
pgw auth_users                   # Poll every 2 seconds, show count + recent
pgw payments 5                   # Poll every 5 seconds
```

Continuously polls the table and displays the row count and most recent rows. Ctrl+C to stop.

### `pghelp` — Command Reference

```fish
pghelp                           # Print all available pg commands
```

## Dot Notation

All `pg*` commands support `database.table` dot notation:

```fish
pg anachak_dev.auth_users        # ✅ explicit database
pg auth_users                    # ✅ uses $PG_DB default
pgc rust_grpc.payments           # ✅ count from different db
pgs anachak_dev.subscriptions    # ✅ schema from specific db
pgf other_db.users admin         # ✅ search in specific db
```

The dot is split internally: everything before the dot is the database, after is the table.

## Common Workflows

### Inspect a module's data

```fish
pguse anachak_dev
pgt                              # see all tables
pgs payments                     # understand schema
pgc payments                     # how many rows?
pgl payments 5                   # peek at recent data
pgf payments pending status      # find pending payments
```

### Debug a specific record

```fish
pgq "SELECT * FROM auth_users WHERE email = 'admin@example.com'"
pgq "SELECT p.*, s.plan FROM payments p JOIN subscriptions s ON s.branch_id = p.branch_id WHERE p.id = '01HXY...'"
```

### Quick cleanup during dev

```fish
pgx "DELETE FROM sessions"
pgx "DELETE FROM otps"
pgx "UPDATE auth_users SET is_active = true"
```

## Important Notes

- **Dev-only tools** — table names are not parameterized, not safe for production
- **Requires `psql` and `jq`** installed locally
- **Connects to localhost** by default (standard PostgreSQL connection)
- **Universal variable `$PG_DB`** persists across sessions — set once, use everywhere
