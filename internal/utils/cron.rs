use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use prometheus::{HistogramOpts, HistogramVec, IntCounterVec, Opts, Registry};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{error, info};

type AsyncJobFn =
    Box<dyn Fn() -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> + Send + Sync>;

/// Prometheus metrics for cron job execution.
#[derive(Clone)]
pub struct CronMetrics {
    pub runs_total: IntCounterVec,
    pub duration_seconds: HistogramVec,
}

impl CronMetrics {
    pub fn new(registry: &Registry) -> Self {
        let runs_total = IntCounterVec::new(
            Opts::new("cron_job_runs_total", "Total cron job executions"),
            &["job", "status"],
        )
        .unwrap();

        let duration_seconds = HistogramVec::new(
            HistogramOpts::new("cron_job_duration_seconds", "Cron job execution duration")
                .buckets(vec![0.001, 0.01, 0.1, 0.5, 1.0, 5.0, 30.0, 60.0]),
            &["job"],
        )
        .unwrap();

        registry.register(Box::new(runs_total.clone())).unwrap();
        registry
            .register(Box::new(duration_seconds.clone()))
            .unwrap();

        Self {
            runs_total,
            duration_seconds,
        }
    }
}

/// A recurring background job.
pub struct CronJob {
    pub name: String,
    pub interval: Duration,
    pub func: AsyncJobFn,
}

/// Manages recurring background tasks.
/// Jobs run on `tokio::spawn` and are cancelled via a shared shutdown signal.
pub struct CronScheduler {
    jobs: Vec<CronJob>,
    handles: Vec<JoinHandle<()>>,
    stop_tx: watch::Sender<bool>,
    stop_rx: watch::Receiver<bool>,
    metrics: Option<CronMetrics>,
}

impl CronScheduler {
    pub fn new() -> Self {
        let (stop_tx, stop_rx) = watch::channel(false);
        Self {
            jobs: Vec::new(),
            handles: Vec::new(),
            stop_tx,
            stop_rx,
            metrics: None,
        }
    }

    /// Attach Prometheus metrics (call before `start`).
    pub fn with_metrics(&mut self, registry: &Registry) {
        self.metrics = Some(CronMetrics::new(registry));
    }

    /// Register a recurring job.
    pub fn register<F, Fut>(&mut self, name: &str, interval: Duration, func: F)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), String>> + Send + 'static,
    {
        self.jobs.push(CronJob {
            name: name.to_string(),
            interval,
            func: Box::new(move || Box::pin(func())),
        });
    }

    /// Start all registered jobs in background tasks.
    pub fn start(&mut self) {
        // Drain jobs so we own them
        let jobs: Vec<CronJob> = self.jobs.drain(..).collect();

        for job in jobs {
            let name = job.name.clone();
            let interval = job.interval;
            let func = job.func;
            let mut stop = self.stop_rx.clone();
            let metrics = self.metrics.clone();

            let handle = tokio::spawn(async move {
                info!(job = %name, interval_secs = interval.as_secs(), "Cron job started");

                // Run immediately on start
                execute(&name, &func, metrics.as_ref()).await;

                let mut ticker = tokio::time::interval(interval);
                ticker.tick().await; // consume the immediate tick

                loop {
                    tokio::select! {
                        _ = ticker.tick() => {
                            execute(&name, &func, metrics.as_ref()).await;
                        }
                        _ = stop.changed() => {
                            info!(job = %name, "Cron job stopped");
                            return;
                        }
                    }
                }
            });

            self.handles.push(handle);
        }
    }

    /// Stop all jobs gracefully.
    pub async fn stop(&mut self) {
        let _ = self.stop_tx.send(true);
        for handle in self.handles.drain(..) {
            let _ = handle.await;
        }
        info!("All cron jobs stopped");
    }
}

impl Default for CronScheduler {
    fn default() -> Self {
        Self::new()
    }
}

async fn execute(name: &str, func: &AsyncJobFn, metrics: Option<&CronMetrics>) {
    let start = std::time::Instant::now();
    let result = func().await;
    let elapsed = start.elapsed();
    let elapsed_secs = elapsed.as_secs_f64();

    match &result {
        Ok(()) => {
            info!(job = %name, elapsed_ms = %elapsed.as_millis(), "Cron job executed");
            if let Some(m) = metrics {
                m.runs_total.with_label_values(&[name, "ok"]).inc();
            }
        }
        Err(e) => {
            error!(job = %name, elapsed_ms = %elapsed.as_millis(), error = %e, "Cron job failed");
            if let Some(m) = metrics {
                m.runs_total.with_label_values(&[name, "error"]).inc();
            }
        }
    }

    if let Some(m) = metrics {
        m.duration_seconds
            .with_label_values(&[name])
            .observe(elapsed_secs);
    }
}
