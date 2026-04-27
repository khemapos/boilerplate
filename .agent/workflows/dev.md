---
description: Start backend dev server with hot reload
---

# /dev

Starts the Rust backend with cargo-watch for hot reloading.

## Steps

### 1. Start Backend

// turbo
Run `cargo watch -x run --no-restart` from `/Users/sino/Documents/GitHub/anachak_rust` in the background.

This starts:
- gRPC server on `:50050`
- Prometheus metrics on `:9090`
- WebSocket notifications on `:9091`

### 2. Verify

Wait a few seconds for compilation + startup, then:

// turbo
Run `grpcurl -plaintext localhost:50050 list` from `/Users/sino/Documents/GitHub/anachak_rust` to verify gRPC services.
