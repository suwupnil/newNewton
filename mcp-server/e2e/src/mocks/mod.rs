pub mod github;
pub mod jev;
pub mod judge0;
pub mod lms;
pub mod mess;
pub mod state;
pub mod supabase;

use anyhow::{Context, Result};
use axum::Router;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use state::{RecordedRequest, SharedMockState};

pub struct SpawnedServer {
    pub addr: SocketAddr,
    pub base_url: String,
}

struct ServerThreadGuard {
    shutdown_tx: Option<oneshot::Sender<()>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Drop for ServerThreadGuard {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(());
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

async fn bind_and_serve(
    router: Router,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) -> Result<(SpawnedServer, tokio::task::JoinHandle<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let base_url = format!("http://127.0.0.1:{}", addr.port());
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = shutdown.changed().await;
            })
            .await;
    });
    Ok((SpawnedServer { addr, base_url }, handle))
}

pub struct MockServers {
    pub state: SharedMockState,
    pub lms: SpawnedServer,
    pub judge0: SpawnedServer,
    pub jev: SpawnedServer,
    pub mess: SpawnedServer,
    pub supabase_rest: SpawnedServer,
    pub supabase_edge: SpawnedServer,
    pub github: SpawnedServer,
    _runtime_guard: ServerThreadGuard,
}

impl MockServers {
    /// Starts all 7 ephemeral `127.0.0.1:0` Axum mock servers on a dedicated
    /// background Tokio runtime thread so synchronous/blocking test calls
    /// (`Command::output`, `McpSession::read_json_timeout`, `PtySession`)
    /// never starve the mock HTTP servers even inside single-threaded `#[tokio::test]`.
    pub async fn start() -> Result<Self> {
        let state = SharedMockState::default();
        let state_bg = state.clone();

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(Vec<SpawnedServer>, oneshot::Sender<()>)>>();

        let join = std::thread::Builder::new()
            .name("e2e-mock-servers".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.into()));
                        return;
                    }
                };

                rt.block_on(async move {
                    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
                    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();

                    let res: Result<Vec<SpawnedServer>> = async {
                        let (lms, _) =
                            bind_and_serve(lms::router(state_bg.lms.clone()), stop_rx.clone())
                                .await?;
                        let (judge0, _) = bind_and_serve(
                            judge0::router(state_bg.judge0.clone()),
                            stop_rx.clone(),
                        )
                        .await?;
                        let (jev, _) =
                            bind_and_serve(jev::router(state_bg.jev.clone()), stop_rx.clone())
                                .await?;
                        let (mess, _) =
                            bind_and_serve(mess::router(state_bg.mess.clone()), stop_rx.clone())
                                .await?;
                        let (sb_rest, _) = bind_and_serve(
                            supabase::rest_router(state_bg.supabase.clone()),
                            stop_rx.clone(),
                        )
                        .await?;
                        let (sb_edge, _) = bind_and_serve(
                            supabase::edge_router(state_bg.supabase.clone()),
                            stop_rx.clone(),
                        )
                        .await?;
                        let (gh, _) = bind_and_serve(
                            github::router(state_bg.github.clone()),
                            stop_rx.clone(),
                        )
                        .await?;
                        Ok(vec![lms, judge0, jev, mess, sb_rest, sb_edge, gh])
                    }
                    .await;

                    match res {
                        Ok(servers) => {
                            let _ = ready_tx.send(Ok((servers, shutdown_tx)));
                            let _ = shutdown_rx.await;
                            let _ = stop_tx.send(true);
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(e));
                        }
                    }
                });
            })
            .context("Failed to spawn mock server thread")?;

        let (mut servers, shutdown_tx) = ready_rx
            .recv()
            .context("Mock server thread exited before ready")??;
        let github = servers.pop().unwrap();
        let supabase_edge = servers.pop().unwrap();
        let supabase_rest = servers.pop().unwrap();
        let mess = servers.pop().unwrap();
        let jev = servers.pop().unwrap();
        let judge0 = servers.pop().unwrap();
        let lms = servers.pop().unwrap();

        Ok(Self {
            state,
            lms,
            judge0,
            jev,
            mess,
            supabase_rest,
            supabase_edge,
            github,
            _runtime_guard: ServerThreadGuard {
                shutdown_tx: Some(shutdown_tx),
                join: Some(join),
            },
        })
    }

    pub fn lms_url(&self) -> &str {
        &self.lms.base_url
    }

    pub fn judge0_url(&self) -> &str {
        &self.judge0.base_url
    }

    pub fn jev_url(&self) -> String {
        format!("{}/v1/systemone", self.jev.base_url)
    }

    pub fn mess_url(&self) -> &str {
        &self.mess.base_url
    }

    pub fn supabase_url(&self) -> &str {
        &self.supabase_rest.base_url
    }

    pub fn supabase_edge_url(&self) -> String {
        format!("{}/functions/v1/sync-quizzes", self.supabase_edge.base_url)
    }

    pub fn github_releases_url(&self) -> String {
        format!(
            "{}/repos/suwupnil/newton-enhancer/releases?per_page=1",
            self.github.base_url
        )
    }

    pub fn lms_requests(&self) -> Vec<RecordedRequest> {
        self.state.lms.lock().unwrap().requests.clone()
    }

    pub fn judge0_requests(&self) -> Vec<RecordedRequest> {
        self.state.judge0.lock().unwrap().requests.clone()
    }

    pub fn jev_requests(&self) -> Vec<RecordedRequest> {
        self.state.jev.lock().unwrap().requests.clone()
    }

    pub fn mess_requests(&self) -> Vec<RecordedRequest> {
        self.state.mess.lock().unwrap().requests.clone()
    }

    pub fn supabase_rest_requests(&self) -> Vec<RecordedRequest> {
        self.state.supabase.lock().unwrap().rest_requests.clone()
    }

    pub fn supabase_edge_requests(&self) -> Vec<RecordedRequest> {
        self.state.supabase.lock().unwrap().edge_requests.clone()
    }

    pub fn github_requests(&self) -> Vec<RecordedRequest> {
        self.state.github.lock().unwrap().requests.clone()
    }

    pub fn clear_all_requests(&self) {
        self.state.lms.lock().unwrap().requests.clear();
        self.state.judge0.lock().unwrap().requests.clear();
        self.state.jev.lock().unwrap().requests.clear();
        self.state.mess.lock().unwrap().requests.clear();
        {
            let mut sb = self.state.supabase.lock().unwrap();
            sb.rest_requests.clear();
            sb.edge_requests.clear();
        }
        self.state.github.lock().unwrap().requests.clear();
    }
}
