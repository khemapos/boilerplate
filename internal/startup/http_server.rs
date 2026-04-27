use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use http_body_util::Full;
use hyper::body::Bytes;
use hyper::service::service_fn;
use hyper::{Request as HyperRequest, Response as HyperResponse};
use hyper_util::rt::TokioIo;
use sqlx::PgPool;
use tokio::sync::watch;
use tracing::info;

/// Create a TCP listener with SO_REUSEADDR + SO_REUSEPORT so ports are freed immediately on exit.
fn reuse_listener(addr: SocketAddr) -> std::io::Result<tokio::net::TcpListener> {
    let socket = socket2::Socket::new(
        socket2::Domain::for_address(addr),
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )?;
    socket.set_reuse_address(true)?;
    #[cfg(not(windows))]
    socket.set_reuse_port(true)?;
    socket.set_nonblocking(true)?;
    socket.bind(&addr.into())?;
    socket.listen(1024)?;
    tokio::net::TcpListener::from_std(socket.into())
}

use crate::internal::interceptors::metrics::GrpcMetrics;
use crate::internal::utils::broadcaster::NotificationBroadcaster;
use crate::internal::utils::jwt::JwtManager;
use crate::internal::utils::ws_notifications;

/// Handle returned from `spawn` — call `shutdown()` to stop WS + metrics servers.
pub struct SideChannelHandle {
    stop_tx: watch::Sender<bool>,
}

impl SideChannelHandle {
    /// Signal both side-channel servers to stop accepting new connections.
    pub fn shutdown(&self) {
        let _ = self.stop_tx.send(true);
    }
}

/// Spawn side-channel HTTP servers for:
/// - `GET /metrics` — Prometheus metrics
/// - `GET /health` — Simple health check
/// - `ws://host:ws_port/ws/notifications` — WebSocket notifications
///
/// Returns a handle that can be used to shut down both servers on Ctrl+C.
pub fn spawn(
    metrics: Arc<GrpcMetrics>,
    port: u16,
    ws_port: u16,
    broadcaster: Arc<NotificationBroadcaster>,
    jwt: Arc<JwtManager>,
    database: PgPool,
) -> SideChannelHandle {
    let (stop_tx, stop_rx) = watch::channel(false);
    let start = Instant::now();

    spawn_metrics_server(metrics, port, stop_rx.clone(), database, start);
    spawn_ws_server(ws_port, broadcaster, jwt, stop_rx);

    SideChannelHandle { stop_tx }
}

fn spawn_metrics_server(
    metrics: Arc<GrpcMetrics>,
    port: u16,
    mut stop: watch::Receiver<bool>,
    database: PgPool,
    start: Instant,
) {
    tokio::spawn(async move {
        let addr: SocketAddr = ([0, 0, 0, 0], port).into();
        let listener = match reuse_listener(addr) {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(port, error = %e, "Failed to bind HTTP server");
                return;
            }
        };
        info!(
            port,
            "HTTP side-channel server listening (metrics + health)"
        );

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, _) = match result {
                        Ok(conn) => conn,
                        Err(_) => continue,
                    };

                    let metrics = metrics.clone();
                    let db = database.clone();
                    let boot = start;

                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        let svc = service_fn(move |req: HyperRequest<hyper::body::Incoming>| {
                            let metrics = metrics.clone();
                            let db = db.clone();
                            async move {
                                match req.uri().path() {
                                    "/metrics" => {
                                        let body = metrics.encode();
                                        Ok::<_, hyper::Error>(
                                            HyperResponse::builder()
                                                .header(
                                                    "content-type",
                                                    "text/plain; version=0.0.4; charset=utf-8",
                                                )
                                                .body(Full::new(Bytes::from(body)))
                                                .unwrap(),
                                        )
                                    }
                                    "/health" => {
                                        let db_ok = sqlx::query("SELECT 1")
                                            .execute(&db)
                                            .await
                                            .is_ok();
                                        let uptime = boot.elapsed().as_secs();
                                        let pool_size = db.size();
                                        let pool_idle = db.num_idle() as u32;
                                        let pool_active = pool_size - pool_idle;
                                        let (status, code) = if db_ok {
                                            ("ok", 200)
                                        } else {
                                            ("degraded", 503)
                                        };
                                        let body = format!(
                                            r#"{{"status":"{status}","db":{db_ok},"uptime_secs":{uptime},"pool":{{"active":{pool_active},"idle":{pool_idle},"size":{pool_size}}}}}"#
                                        );
                                        Ok(HyperResponse::builder()
                                            .status(code)
                                            .header("content-type", "application/json")
                                            .body(Full::new(Bytes::from(body)))
                                            .unwrap())
                                    }
                                    _ => Ok(HyperResponse::builder()
                                        .status(404)
                                        .body(Full::new(Bytes::from("Not Found")))
                                        .unwrap()),
                                }
                            }
                        });
                        let _ = hyper::server::conn::http1::Builder::new()
                            .serve_connection(io, svc)
                            .await;
                    });
                }
                _ = stop.changed() => {
                    info!(port, "HTTP side-channel server stopped");
                    return;
                }
            }
        }
    });
}

fn spawn_ws_server(
    ws_port: u16,
    broadcaster: Arc<NotificationBroadcaster>,
    jwt: Arc<JwtManager>,
    mut stop: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        let addr: SocketAddr = ([0, 0, 0, 0], ws_port).into();
        let listener = match reuse_listener(addr) {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(port = ws_port, error = %e, "Failed to bind WebSocket server");
                return;
            }
        };
        info!(port = ws_port, "WebSocket notification server listening");

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, peer_addr) = match result {
                        Ok(conn) => conn,
                        Err(_) => continue,
                    };

                    let broadcaster = broadcaster.clone();
                    let jwt = jwt.clone();

                    tokio::spawn(async move {
                        // Shared state to extract from handshake callback
                        let shared_company = Arc::new(std::sync::Mutex::new(String::new()));
                        let shared_branch = Arc::new(std::sync::Mutex::new(String::new()));
                        let sc = shared_company.clone();
                        let sb = shared_branch.clone();

                        #[allow(clippy::result_large_err)]
                        let ws_stream = tokio_tungstenite::accept_hdr_async(
                            stream,
                            move |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
                                  response: tokio_tungstenite::tungstenite::handshake::server::Response| {
                                let uri = req.uri().to_string();
                                let params = ws_notifications::parse_query_params(&uri);

                                let token = params.get("token").cloned().unwrap_or_default();
                                let company_id = params.get("company_id").cloned().unwrap_or_default();
                                let branch_id = params.get("branch_id").cloned().unwrap_or_default();

                                // Validate JWT
                                if token.is_empty() || jwt.validate_access_token(&token).is_err() {
                                    return Err(http::Response::builder()
                                        .status(401)
                                        .body(Some("Unauthorized".to_string()))
                                        .unwrap());
                                }

                                if company_id.is_empty() || branch_id.is_empty() {
                                    return Err(http::Response::builder()
                                        .status(400)
                                        .body(Some("Missing company_id or branch_id".to_string()))
                                        .unwrap());
                                }

                                // Store extracted params for use after handshake
                                *sc.lock().unwrap() = company_id;
                                *sb.lock().unwrap() = branch_id;

                                Ok(response)
                            },
                        )
                        .await;

                        match ws_stream {
                            Ok(ws) => {
                                let company_id = shared_company.lock().unwrap().clone();
                                let branch_id = shared_branch.lock().unwrap().clone();

                                tracing::info!(
                                    peer = %peer_addr,
                                    company_id = %company_id,
                                    branch_id = %branch_id,
                                    "WebSocket client connected"
                                );

                                // Run the notification streaming loop
                                ws_notifications::handle_ws_stream(ws, company_id, branch_id, broadcaster)
                                    .await;
                            }
                            Err(e) => {
                                tracing::debug!(peer = %peer_addr, error = %e, "WebSocket handshake rejected");
                            }
                        }
                    });
                }
                _ = stop.changed() => {
                    info!(port = ws_port, "WebSocket server stopped");
                    return;
                }
            }
        }
    });
}
