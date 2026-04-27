# Error Handling

## AppError Enum

```rust
pub enum AppError {
    NotFound(String),           // → Status::not_found
    AlreadyExists(String),      // → Status::already_exists
    Unauthenticated(String),    // → Status::unauthenticated
    PermissionDenied(String),   // → Status::permission_denied
    InvalidArgument(String),    // → Status::invalid_argument
    FailedPrecondition(String), // → Status::failed_precondition
    Internal(String),           // → Status::internal (message hidden from client)
}
```

## ErrorCode — Machine-Readable Codes

Injected into gRPC trailing metadata as `x-error-code`. Clients use these for UI routing.

Categories: Auth (`AUTH_EXPIRED_TOKEN`, `AUTH_2FA_REQUIRED`, etc.), Resource (`RESOURCE_NOT_FOUND`), Permission (`SUBSCRIPTION_REQUIRED`), Input (`VALIDATION_FAILED`, `RATE_LIMITED`), Payment (`PAYMENT_EXPIRED`), System (`INTERNAL_ERROR`).

## Usage

```rust
// Auto-conversion via ?
let user = self.repo.find_user_by_id(&user_id).await?;

// Direct construction
return Err(AppError::AlreadyExists("Phone already registered".into()).into());

// With error code
return Err(AppError::Unauthenticated("Token expired".into())
    .with_code(ErrorCode::AuthExpiredToken));
```

## SQLx Auto-Mapping

| SQLx Error | AppError |
|---|---|
| `RowNotFound` | `NotFound` |
| PG `23505` (unique) | `AlreadyExists` |
| PG `23503` (FK) | `FailedPrecondition` |
| Other | `Internal` (logged, hidden) |

## Validation Builder

```rust
Validator::new()
    .required("email", &req.email)
    .email("email", &req.email)
    .min_len("password", &req.password, 8)
    .check()?;
```

## Rules

1. Never expose internal errors to clients
2. Always use `AppError` — don't construct `Status` directly
3. Prefer `?` operator for auto-conversion
4. Use `with_code()` for client-actionable errors
5. Fire-and-forget side effects use `let _ =`
