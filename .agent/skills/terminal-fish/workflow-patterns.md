# Dev Workflow Patterns

Common terminal workflows using the fish shell aliases for the Anachak platform.

## Starting a Dev Session

```fish
dg                          # Navigate to GitHub repos
cd anachak_rust             # Enter the project
cw                          # Start Rust backend with hot reload
```

In a second terminal:
```fish
cd anachak_rust/web
bun run dev                 # Start frontend dev server
```

## Full Rebuild Cycle

```fish
kk                          # Kill all lingering dev processes
cc                          # Quick compile check
ct                          # Run tests
cw                          # Start fresh
```

## Database-First Development

```fish
# 1. Check current state
pguse                       # Confirm active database
pgt                         # List all tables

# 2. Write migration
# Create migrations/NNN_add_invoices.sql

# 3. Restart to apply
# Ctrl+C the cargo watch, it auto-applies migrations on startup
cw

# 4. Verify
pgt                         # Should show new table
pgs invoices                # Check schema matches intent
```

## Testing a New RPC End-to-End

```fish
# 1. Start the server
cw

# 2. In another terminal — verify the service registered
list
show anachak.billing.v1.BillingService

# 3. Check the request format
desc anachak.billing.v1.CreatePaymentRequest

# 4. Call it
call '{"company_id":"...","plan":"monthly"}' anachak.billing.v1.BillingService/CreatePayment

# 5. Verify in database
pg payments
pgc payments
```

## Quick Deploy

```fish
cc                          # Ensure it compiles
ct                          # Ensure tests pass
ship "feat: add invoice module"  # Stage, commit, push — triggers CI/CD
```

## Debugging Data Issues

```fish
# Find specific records
pgf auth_users admin email
pgq "SELECT * FROM auth_users WHERE id = '01HXY...'"

# Check relationships
pgq "SELECT p.id, p.status, s.plan FROM payments p LEFT JOIN subscriptions s ON s.branch_id = p.branch_id"

# Quick cleanup
pgx "DELETE FROM sessions WHERE expires_at < NOW()"
pgx "DELETE FROM otps"

# Monitor changes in real-time
pgw payments 3              # Watch payments table every 3 seconds
```

## Port Conflict Resolution

```fish
ports                       # See what's listening
kk                          # Nuclear option — kill all dev ports
cw                          # Restart clean
```

## Multi-Database Inspection

```fish
pguse anachak_dev           # Switch to dev
pg auth_users               # Check dev data

pguse anachak_test          # Switch to test
pg auth_users               # Check test data

# Or use dot notation without switching
pg anachak_dev.auth_users
pg anachak_test.auth_users
```

## CI/CD Workflow

```fish
# Pre-push checks (mirrors CI)
cc                          # cargo check
cargo clippy -- -D warnings # lint
ct                          # cargo test
cargo fmt -- --check        # format check

# If all pass:
ship "fix: resolve billing edge case"
```
