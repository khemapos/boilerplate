use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// Circuit breaker states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,   // normal operation
    Open,     // failing, reject calls
    HalfOpen, // testing recovery
}

impl std::fmt::Display for CircuitState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => write!(f, "closed"),
            Self::Open => write!(f, "open"),
            Self::HalfOpen => write!(f, "half-open"),
        }
    }
}

/// A thread-safe circuit breaker that wraps fallible operations.
///
/// ```ignore
/// let cb = CircuitBreaker::new("email", 5, Duration::from_secs(60));
/// let result = cb.call(|| send_email(&to, &body)).await;
/// ```
pub struct CircuitBreaker {
    inner: Mutex<Inner>,
    name: String,
}

struct Inner {
    state: CircuitState,
    failures: u32,
    successes: u32,
    max_failures: u32,
    reset_timeout: Duration,
    half_open_max: u32,
    last_failure: Option<Instant>,
}

impl CircuitBreaker {
    pub fn new(name: &str, max_failures: u32, reset_timeout: Duration) -> Self {
        Self {
            name: name.to_string(),
            inner: Mutex::new(Inner {
                state: CircuitState::Closed,
                failures: 0,
                successes: 0,
                max_failures,
                reset_timeout,
                half_open_max: 2,
                last_failure: None,
            }),
        }
    }

    /// Execute a fallible closure through the circuit breaker.
    pub async fn call<F, Fut, T, E>(&self, f: F) -> Result<T, CircuitError<E>>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<T, E>>,
    {
        // Check state
        {
            let mut inner = self.inner.lock();
            match inner.state {
                CircuitState::Open => {
                    if let Some(last) = inner.last_failure {
                        if last.elapsed() > inner.reset_timeout {
                            inner.state = CircuitState::HalfOpen;
                            inner.successes = 0;
                            tracing::info!(breaker=%self.name, "circuit half-open, testing");
                        } else {
                            return Err(CircuitError::Open(self.name.clone()));
                        }
                    } else {
                        return Err(CircuitError::Open(self.name.clone()));
                    }
                }
                CircuitState::Closed | CircuitState::HalfOpen => {}
            }
        }

        // Execute
        match f().await {
            Ok(val) => {
                let mut inner = self.inner.lock();
                inner.successes += 1;
                if inner.state == CircuitState::HalfOpen && inner.successes >= inner.half_open_max {
                    inner.state = CircuitState::Closed;
                    inner.failures = 0;
                    tracing::info!(breaker=%self.name, "circuit closed (recovered)");
                }
                if inner.state == CircuitState::Closed {
                    inner.failures = 0;
                }
                Ok(val)
            }
            Err(e) => {
                let mut inner = self.inner.lock();
                inner.failures += 1;
                inner.last_failure = Some(Instant::now());
                if inner.failures >= inner.max_failures {
                    inner.state = CircuitState::Open;
                    tracing::warn!(breaker=%self.name, failures=inner.failures, "circuit opened");
                }
                Err(CircuitError::Inner(e))
            }
        }
    }

    #[allow(dead_code)]
    pub fn state(&self) -> CircuitState {
        self.inner.lock().state
    }

    #[allow(dead_code)]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Error returned by [`CircuitBreaker::call`].
#[derive(Debug)]
pub enum CircuitError<E> {
    /// The circuit is open — call was rejected without executing.
    Open(String),
    /// The inner function returned an error.
    Inner(E),
}

impl<E: std::fmt::Display> std::fmt::Display for CircuitError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(name) => write!(f, "circuit breaker '{name}' is open"),
            Self::Inner(e) => write!(f, "{e}"),
        }
    }
}
