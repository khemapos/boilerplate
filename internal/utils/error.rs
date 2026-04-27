use tonic::Status;
use tracing::error;

/// Machine-readable error codes sent to clients via gRPC metadata.
/// Clients use these to decide which UI state to show without parsing messages.
#[derive(Debug, Clone, Copy)]
pub enum ErrorCode {
    // Auth
    AuthExpiredToken,
    AuthInvalidToken,
    AuthInvalidCredentials,
    AuthAccountLocked,
    AuthAccountNotVerified,
    Auth2faRequired,
    Auth2faInvalid,

    // Resource
    ResourceNotFound,
    ResourceAlreadyExists,
    ResourceConflict,

    // Permission
    PermissionDenied,
    SubscriptionRequired,
    SubscriptionExpired,

    // Input
    ValidationFailed,
    RateLimited,

    // Payment
    PaymentFailed,
    PaymentExpired,
    PaymentDuplicate,

    // System
    InternalError,
    ServiceUnavailable,
    DatabaseError,
}

impl ErrorCode {
    /// Returns the wire-format string sent to clients.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AuthExpiredToken => "AUTH_EXPIRED_TOKEN",
            Self::AuthInvalidToken => "AUTH_INVALID_TOKEN",
            Self::AuthInvalidCredentials => "AUTH_INVALID_CREDENTIALS",
            Self::AuthAccountLocked => "AUTH_ACCOUNT_LOCKED",
            Self::AuthAccountNotVerified => "AUTH_ACCOUNT_NOT_VERIFIED",
            Self::Auth2faRequired => "AUTH_2FA_REQUIRED",
            Self::Auth2faInvalid => "AUTH_2FA_INVALID",
            Self::ResourceNotFound => "RESOURCE_NOT_FOUND",
            Self::ResourceAlreadyExists => "RESOURCE_ALREADY_EXISTS",
            Self::ResourceConflict => "RESOURCE_CONFLICT",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::SubscriptionRequired => "SUBSCRIPTION_REQUIRED",
            Self::SubscriptionExpired => "SUBSCRIPTION_EXPIRED",
            Self::ValidationFailed => "VALIDATION_FAILED",
            Self::RateLimited => "RATE_LIMITED",
            Self::PaymentFailed => "PAYMENT_FAILED",
            Self::PaymentExpired => "PAYMENT_EXPIRED",
            Self::PaymentDuplicate => "PAYMENT_DUPLICATE",
            Self::InternalError => "INTERNAL_ERROR",
            Self::ServiceUnavailable => "SERVICE_UNAVAILABLE",
            Self::DatabaseError => "DATABASE_ERROR",
        }
    }
}

/// Unified application error that converts cleanly into gRPC `Status`.
#[derive(Debug)]
pub enum AppError {
    /// A resource was not found (maps to `NOT_FOUND`).
    NotFound(String),
    /// The request conflicts with existing state (maps to `ALREADY_EXISTS`).
    AlreadyExists(String),
    /// The caller failed authentication (maps to `UNAUTHENTICATED`).
    Unauthenticated(String),
    /// The caller lacks permission (maps to `PERMISSION_DENIED`).
    PermissionDenied(String),
    /// The request is malformed or invalid (maps to `INVALID_ARGUMENT`).
    InvalidArgument(String),
    /// A precondition was not met (maps to `FAILED_PRECONDITION`).
    FailedPrecondition(String),
    /// An internal, unexpected error (maps to `INTERNAL`).
    /// The inner string is logged but **never** sent to the client.
    Internal(String),
}

impl AppError {
    /// Attach a machine-readable error code and convert to gRPC Status.
    pub fn with_code(self, code: ErrorCode) -> Status {
        let mut status: Status = self.into();
        // Inject the error code into gRPC trailing metadata
        if let Ok(val) = code.as_str().parse() {
            status.metadata_mut().insert("x-error-code", val);
        }
        status
    }
}

impl From<AppError> for Status {
    fn from(err: AppError) -> Self {
        match err {
            AppError::NotFound(msg) => {
                let mut s = Status::not_found(&msg);
                if let Ok(val) = ErrorCode::ResourceNotFound.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::AlreadyExists(msg) => {
                let mut s = Status::already_exists(&msg);
                if let Ok(val) = ErrorCode::ResourceAlreadyExists.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::Unauthenticated(msg) => {
                let mut s = Status::unauthenticated(&msg);
                if let Ok(val) = ErrorCode::AuthInvalidCredentials.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::PermissionDenied(msg) => {
                let mut s = Status::permission_denied(&msg);
                if let Ok(val) = ErrorCode::PermissionDenied.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::InvalidArgument(msg) => {
                let mut s = Status::invalid_argument(&msg);
                if let Ok(val) = ErrorCode::ValidationFailed.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::FailedPrecondition(msg) => {
                let mut s = Status::failed_precondition(&msg);
                if let Ok(val) = ErrorCode::SubscriptionRequired.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
            AppError::Internal(msg) => {
                // Log the real error server-side but hide from client
                error!(internal_error = %msg, "Internal server error");
                let mut s = Status::internal("An internal error occurred. Please try again later.");
                if let Ok(val) = ErrorCode::InternalError.as_str().parse() {
                    s.metadata_mut().insert("x-error-code", val);
                }
                s
            }
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => AppError::NotFound("Resource not found".into()),
            sqlx::Error::Database(db_err) => {
                // PostgreSQL unique violation error code
                if db_err.code().as_deref() == Some("23505") {
                    AppError::AlreadyExists("Resource already exists".into())
                } else if db_err.code().as_deref() == Some("23503") {
                    // Foreign key violation
                    AppError::FailedPrecondition("Referenced resource does not exist".into())
                } else {
                    error!(db_error = %err, "PostgreSQL operation failed");
                    AppError::Internal("Database operation failed".into())
                }
            }
            _ => {
                error!(db_error = %err, "PostgreSQL operation failed");
                AppError::Internal("Database operation failed".into())
            }
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::NotFound(msg) => write!(f, "Not found: {}", msg),
            AppError::AlreadyExists(msg) => write!(f, "Already exists: {}", msg),
            AppError::Unauthenticated(msg) => write!(f, "Unauthenticated: {}", msg),
            AppError::PermissionDenied(msg) => write!(f, "Permission denied: {}", msg),
            AppError::InvalidArgument(msg) => write!(f, "Invalid argument: {}", msg),
            AppError::FailedPrecondition(msg) => write!(f, "Failed precondition: {}", msg),
            AppError::Internal(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}

/// Convenience type alias.
pub type AppResult<T> = Result<T, AppError>;
