---
description: Deploy to Cloud Run or verify CI pipeline status
---

# /deploy

Triggers deployment or verifies CI status.

## Steps

### 1. Pre-Deploy Checks

// turbo
Run `cargo check` from `/Users/sino/Documents/GitHub/anachak_rust`.

// turbo
Run `cargo clippy -- -D warnings` from `/Users/sino/Documents/GitHub/anachak_rust`.

// turbo
Run `cargo test` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 2. Push to Main

This triggers the GitHub Actions CI pipeline which:
1. Runs `cargo fmt --check`, `clippy`, `build`, `test`
2. Runs integration tests against PostgreSQL
3. Builds + pushes Docker image to `ghcr.io`

### 3. Check CI Status

// turbo
Run `gh run list --limit 5` from `/Users/sino/Documents/GitHub/anachak_rust`.

### 4. Deploy to Cloud Run (Manual)

Run `gcloud run deploy anachak --image ghcr.io/khemapos/anachak_rust:latest --region asia-southeast1 --platform managed --port 50050 --allow-unauthenticated` from `/Users/sino/Documents/GitHub/anachak_rust`.

### Notes

- CI runs automatically on push to `main`
- Docker image tagged: `latest`, `main`, `<sha>`
- Secrets managed via Google Cloud Secret Manager
- K8s manifests in `k8s/` for self-hosted deployments
