# Proto & Buf

## Overview

Protocol Buffer `.proto` files in `/proto` are the **source of truth** for the API contract. `build.rs` compiles them via `tonic-build` at `cargo build` time.

## Proto Location

```
proto/
├── auth.proto           # ~33 RPCs
├── company.proto        # ~20 RPCs
├── billing.proto        # 7 RPCs (includes server streaming)
├── subscription.proto
├── businesstype.proto
├── coupon.proto
├── role.proto
├── notification.proto
├── currency.proto
├── activity.proto
├── admin.proto
└── health.proto
```

## Proto Conventions

### Package & Options

```protobuf
syntax = "proto3";
package anachak.billing.v1;
```

### RPC Naming

- `Create<Entity>` / `Get<Entity>` / `Update<Entity>` / `Delete<Entity>` / `List<Entity>s`
- Request: `<RpcName>Request`
- Response: `<RpcName>Response`
- Server streaming: `rpc WatchPaymentStatus(WatchPaymentStatusRequest) returns (stream PaymentStatusEvent);`

### Message Design

```protobuf
message CreatePaymentRequest {
  string company_id = 1;
  string branch_id = 2;
  string plan = 3;
  string currency = 4;
  string coupon_code = 5;
  string idempotency_key = 6;
}

message CreatePaymentResponse {
  PaymentInfo payment = 1;
  string message = 2;
}
```

### Common Patterns

- `google.protobuf.Timestamp` for all datetime fields
- `prost_types::Duration` for durations
- Wrapper messages for responses (always has `message: string` field)
- Nested `TokenPair` for auth responses

## build.rs — Proto Compilation

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protos = [
        "proto/auth.proto",
        "proto/company.proto",
        "proto/billing.proto",
        // ... all proto files
    ];

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    tonic_build::configure()
        .build_server(true)
        .build_client(false)  // No client code needed
        .file_descriptor_set_path(out_dir.join("proto_descriptor.bin"))
        .compile_protos(&protos, &["proto/"])?;

    Ok(())
}
```

## Proto Re-exports

In `internal/startup/proto.rs`:

```rust
pub mod proto_auth {
    tonic::include_proto!("anachak.auth.v1");
}
pub mod proto_billing {
    tonic::include_proto!("anachak.billing.v1");
}
// ... for each proto package

pub const FILE_DESCRIPTOR_SET: &[u8] =
    tonic::include_file_descriptor_set!("proto_descriptor");
```

## Using Proto Types in Services

```rust
// Import the generated server trait
use crate::internal::startup::proto::proto_billing::billing_service_server::BillingService;
// Import all message types
use crate::internal::startup::proto::proto_billing::*;
```

## Adding a New Proto File

1. Create `proto/<module>.proto`
2. Add to `build.rs` protos array
3. Add re-export module in `internal/startup/proto.rs`
4. Run `cargo build` to generate code
5. Implement the server trait in `<module>_service.rs`

## Buf (Optional)

If using `buf` CLI for linting:

```bash
buf lint
buf breaking --against '.git#branch=main'
```

Currently, the project uses `tonic-build` directly without `buf generate`.
