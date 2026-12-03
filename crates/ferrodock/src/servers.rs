use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::config::AppConfig;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::servers::{Fleet, ServerParts, ServerService};
use ferrodock_engine::deploy::DeployContext;
use ferrodock_infra::ssh::SshPool;
use tokio_util::sync::CancellationToken;

use crate::container_events::Relay;

const DISCOVERY_INTERVAL: Duration = Duration::from_secs(20);
const RETRY_DELAY: Duration = Duration::from_secs(20);
const TOLERATED_FAILURES: u32 = 3;

pub fn ssh_pool(config: &AppConfig) -> SshPool {
    if cfg!(windows) {
        return SshPool::new(PathBuf::from(r"\\.\pipe\"));
    }
    let sockets = config.data_dir.join("tunnels");
    let _ = std::fs::remove_dir_all(&sockets);
    SshPool::new(sockets)
}

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> ServerService {
    ServerService::new(ServerParts {
        repo: Arc::new(store.clone()),
        secrets: deploy.secrets.clone(),
        audit,
        fleet: deploy.fleet.clone(),
        events: deploy.events.clone(),
        data_dir: config.data_dir.clone(),
    })
}

#[derive(Clone)]
pub struct ServerWatch {
    pub service: ServerService,
    pub fleet: Fleet,
    pub relay: Relay,
}

impl ServerWatch {
    pub fn start(self, shutdown: CancellationToken) {
        tokio::spawn(async move {
            if let Err(error) = self.service.settle_interrupted().await {
                tracing::warn!(code = error.code(), "interrupted server setups not settled");
            }
            let mut followed = HashMap::new();
            loop {
                if let Err(error) = self.discover(&mut followed, &shutdown).await {
                    tracing::warn!(code = error.code(), "servers not listed");
                }
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = tokio::time::sleep(DISCOVERY_INTERVAL) => {}
                }
            }
        });
    }

    async fn discover(
        &self,
        followed: &mut HashMap<Id, CancellationToken>,
        shutdown: &CancellationToken,
    ) -> AppResult<()> {
        let servers = self.service.watched().await?;
        followed.retain(|id, stop| {
            let kept = servers.iter().any(|server| server.id == *id);
            if !kept {
                stop.cancel();
            }
            kept
        });
        for server in servers {
            followed.entry(server.id).or_insert_with(|| {
                let stop = shutdown.child_token();
                tokio::spawn(self.clone().follow(server.id, stop.clone()));
                stop
            });
        }
        Ok(())
    }

    async fn follow(self, id: Id, stop: CancellationToken) {
        let mut failures = 0;
        while !stop.is_cancelled() {
            failures = match self.listen(id, &stop).await {
                Ok(()) => 0,
                Err(error) => {
                    self.record_failure(id, failures, &error).await;
                    failures + 1
                }
            };
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(RETRY_DELAY) => {}
            }
        }
    }

    async fn listen(&self, id: Id, stop: &CancellationToken) -> AppResult<()> {
        let host = self.fleet.host(Some(id)).await?;
        host.docker.info().await?;
        self.service.connection_regained(id).await?;
        self.relay.run(&host.docker, stop).await;
        Ok(())
    }

    async fn record_failure(&self, id: Id, earlier: u32, cause: &AppError) {
        tracing::debug!(code = cause.code(), server = %id, "server not reachable");
        if earlier + 1 >= TOLERATED_FAILURES {
            self.record_loss(id, cause).await;
        }
    }

    async fn record_loss(&self, id: Id, cause: &AppError) {
        if let Err(error) = self.service.connection_lost(id, cause.code()).await {
            tracing::warn!(code = error.code(), "lost server not recorded");
        }
    }
}
