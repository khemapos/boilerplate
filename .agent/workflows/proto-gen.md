---
description: Regenerate proto TypeScript from backend .proto files
---

# /proto-gen

Regenerates the ConnectRPC TypeScript client code from the backend proto files.

## Steps

### 1. Generate TypeScript

// turbo
Run `npx buf generate ../proto --output src/gen` from `/Users/sino/Documents/GitHub/anachak_rust/web`.

### 2. Verify

// turbo
Run `bun run typecheck` from `/Users/sino/Documents/GitHub/anachak_rust/web`.

### Notes

- Source proto files: `proto/*.proto` (backend root)
- Output: `web/src/gen/*_pb.ts`
- Generated files are **read-only** — never hand-edit
- After adding a new proto service, also update `web/src/config/grpc.ts` to add the new client
