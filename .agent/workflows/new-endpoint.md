---
description: Add a new RPC endpoint to an existing module
---

# /new-endpoint

Adds a new RPC to an existing module. Usage: `/new-endpoint <module> <EndpointName>`

## Steps

### 1. Add RPC to Proto

Edit `proto/<module>.proto`:
- Add `rpc <EndpointName>(<EndpointName>Request) returns (<EndpointName>Response)` to the service
- Define `<EndpointName>Request` and `<EndpointName>Response` message types

### 2. Rebuild Proto

// turbo
Run `cargo build` from `/Users/sino/Documents/GitHub/anachak_rust` to regenerate proto code.

### 3. Implement Handler

Edit `internal/modules/<module>/<module>_service.rs`:
- Add the handler method implementing the new RPC
- Follow existing handler pattern: auth → validate → execute → convert → respond

If new data access is needed, add repository method in `internal/modules/<module>/<module>_repo.rs`.

### 4. Verify

// turbo
Run `cargo check` from `/Users/sino/Documents/GitHub/anachak_rust`.

// turbo
Run `cargo clippy -- -D warnings` from `/Users/sino/Documents/GitHub/anachak_rust`.
