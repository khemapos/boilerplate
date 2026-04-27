---
description: Run all linting, type checks, and tests
---

# /check

Runs all verification checks for the Rust backend.

## Steps

### 1. Cargo Check

// turbo
Run `cargo check` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 2. Clippy Lint

// turbo
Run `cargo clippy -- -D warnings` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 3. Cargo Test

// turbo
Run `cargo test` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 4. Format Check

// turbo
Run `cargo fmt -- --check` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 5. Report

Summarize results: which checks passed and which failed.
