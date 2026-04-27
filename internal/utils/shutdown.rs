use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use tracing::{error, info, warn};

type ShutdownFn =
    Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send>;

struct Component {
    name: String,
    shutdown_fn: ShutdownFn,
    timeout: Duration,
}

/// Manages ordered graceful shutdown of registered components.
/// Components shut down in reverse registration order (LIFO).
pub struct ShutdownCoordinator {
    components: Vec<Component>,
}

impl ShutdownCoordinator {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    /// Register a component for graceful shutdown.
    /// Components are shut down in reverse order (LIFO).
    pub fn register<F, Fut>(&mut self, name: &str, timeout: Duration, shutdown_fn: F)
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.components.push(Component {
            name: name.to_string(),
            shutdown_fn: Box::new(move || Box::pin(shutdown_fn())),
            timeout,
        });
    }

    /// Execute shutdown in reverse registration order with per-component timeouts.
    pub async fn shutdown(self) -> Result<(), String> {
        let count = self.components.len();
        info!(components = count, "Starting graceful shutdown");

        let mut first_err: Option<String> = None;

        // Reverse order (LIFO)
        for component in self.components.into_iter().rev() {
            info!(component = %component.name, "Shutting down component");

            let result = tokio::time::timeout(component.timeout, (component.shutdown_fn)()).await;

            match result {
                Ok(Ok(())) => {
                    info!(component = %component.name, "Shutdown complete");
                }
                Ok(Err(e)) => {
                    error!(component = %component.name, error = %e, "Shutdown failed");
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
                Err(_) => {
                    let msg = format!(
                        "Shutdown timeout for {} after {:?}",
                        component.name, component.timeout
                    );
                    error!(%msg);
                    if first_err.is_none() {
                        first_err = Some(msg);
                    }
                }
            }
        }

        if let Some(ref err) = first_err {
            warn!(error = %err, "⚠️ Shutdown completed with errors");
            Err(first_err.unwrap())
        } else {
            info!("✅ Graceful shutdown complete");
            Ok(())
        }
    }
}

impl Default for ShutdownCoordinator {
    fn default() -> Self {
        Self::new()
    }
}
