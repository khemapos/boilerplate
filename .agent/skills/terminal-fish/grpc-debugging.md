# gRPC Debugging

Source: `~/.config/fish/conf.d/zzz_aliases.fish`

Fish shell aliases for debugging gRPC services using `grpcurl`. Commands target `localhost:50050` (Anachak Rust backend) or `localhost:50051` (Go realestate backend). Check alias definitions in `zzz_aliases.fish` for the active port.

## Prerequisites

```fish
brew install grpcurl
```

The backend must have **gRPC reflection enabled** (already configured via `tonic-reflection` in `internal/startup/mod.rs`).

## Commands

### `list` — List All Services

```fish
list
# Output:
# anachak.auth.v1.AuthService
# anachak.billing.v1.BillingService
# anachak.company.v1.CompanyService
# grpc.reflection.v1.ServerReflection
# grpc.health.v1.Health
# ...
```

Equivalent to: `grpcurl -plaintext localhost:50050 list`

### `show` — List RPCs for a Service

```fish
show anachak.auth.v1.AuthService
# Output:
# anachak.auth.v1.AuthService.Login
# anachak.auth.v1.AuthService.Register
# anachak.auth.v1.AuthService.RefreshToken
# ...
```

Equivalent to: `grpcurl -plaintext localhost:50050 list <service>`

### `desc` — Describe a Method or Message

```fish
desc anachak.auth.v1.LoginRequest
# Shows field names, types, and numbers

desc anachak.billing.v1.BillingService.CreatePayment
# Shows input/output types
```

Equivalent to: `grpcurl -plaintext localhost:50050 describe <symbol>`

### `grpc` — Call RPC (No Data)

```fish
grpc anachak.auth.v1.AuthService/GetProfile
# Calls with empty request body
```

Equivalent to: `grpcurl -plaintext localhost:50050 <method>`

### `call` — Call RPC with JSON Data

```fish
call '{"identifier":"admin@test.com","password":"password123"}' anachak.auth.v1.AuthService/Login

call '{"company_id":"01HXY...","branch_id":"01HXZ...","plan":"monthly"}' anachak.billing.v1.BillingService/CreatePayment
```

Equivalent to: `grpcurl -plaintext -d '<json>' localhost:50050 <method>`

### `callj` — Call RPC with Piped JSON

```fish
echo '{"identifier":"admin@test.com"}' | callj anachak.auth.v1.AuthService/Login

cat request.json | callj anachak.billing.v1.BillingService/CreatePayment
```

Reads JSON from stdin. Useful for complex payloads.

## Authenticated Calls

For endpoints requiring auth, pass the JWT token via metadata:

```fish
# First, login to get a token:
call '{"identifier":"admin@test.com","password":"pass123"}' anachak.auth.v1.AuthService/Login
# Copy the access_token from the response

# Then use it:
grpcurl -plaintext \
  -H "authorization: Bearer eyJhbGciOi..." \
  localhost:50050 anachak.auth.v1.AuthService/GetProfile
```

## Common Debugging Workflows

### Verify server is running

```fish
list                              # Should show all services
grpc grpc.health.v1.Health/Check  # Should return SERVING
```

### Test a new endpoint

```fish
# 1. Check it exists
show anachak.billing.v1.BillingService

# 2. See the request format
desc anachak.billing.v1.CreatePaymentRequest

# 3. Call it
call '{"company_id":"...","branch_id":"...","plan":"monthly"}' anachak.billing.v1.BillingService/CreatePayment
```

### Debug auth issues

```fish
# Call without auth (should fail with UNAUTHENTICATED)
grpc anachak.auth.v1.AuthService/GetProfile

# Call with auth
grpcurl -plaintext \
  -H "authorization: Bearer <token>" \
  localhost:50050 anachak.auth.v1.AuthService/GetProfile
```
