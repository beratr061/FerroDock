use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::servers::{ServerRecord, ServerStatus};
use ferrodock_db::{ServerRepo, TeamRepo};
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::ssh::{SshHost, SshPool, SshTarget};
use zeroize::Zeroizing;

use crate::registries::RegistryVault;

const BRIEF_WAIT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone)]
pub struct Host {
    pub server_id: Option<Id>,
    pub docker: DockerEngine,
    pub proxy: ProxyRoutes,
    pub ssh: Option<SshHost>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub proxy_enabled: bool,
    pub address: Option<String>,
}

struct Remote {
    repo: Arc<dyn ServerRepo>,
    teams: Arc<dyn TeamRepo>,
    secrets: SecretBox,
    pool: SshPool,
}

#[derive(Clone)]
pub struct Fleet {
    local: Host,
    remote: Option<Arc<Remote>>,
    registries: Option<Arc<RegistryVault>>,
}

impl std::fmt::Debug for Fleet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Fleet")
    }
}

fn not_found() -> AppError {
    AppError::not_found("SERVER_NOT_FOUND")
}

impl Fleet {
    pub fn local(docker: DockerEngine, proxy: ProxyRoutes) -> Self {
        Self {
            local: Host {
                server_id: None,
                docker,
                proxy,
                ssh: None,
            },
            remote: None,
            registries: None,
        }
    }

    #[must_use]
    pub fn with_registries(mut self, registries: Arc<RegistryVault>) -> Self {
        self.registries = Some(registries);
        self
    }

    #[must_use]
    pub fn with_servers(
        mut self,
        (repo, teams): (Arc<dyn ServerRepo>, Arc<dyn TeamRepo>),
        secrets: SecretBox,
        pool: SshPool,
    ) -> Self {
        self.remote = Some(Arc::new(Remote {
            repo,
            teams,
            secrets,
            pool,
        }));
        self
    }

    pub fn panel(&self) -> &Host {
        &self.local
    }

    pub async fn host(&self, server_id: Option<Id>) -> AppResult<Host> {
        match server_id {
            None => Ok(self.local.clone()),
            Some(id) => self.connect(&self.record(id).await?).await,
        }
    }

    pub async fn signed_in_host(
        &self,
        organization_id: Id,
        server_id: Option<Id>,
    ) -> AppResult<Host> {
        let host = self.host(server_id).await?;
        let Some(registries) = &self.registries else {
            return Ok(host);
        };
        let logins = registries.logins(organization_id).await?;
        Ok(Host {
            docker: host.docker.with_logins(logins),
            ..host
        })
    }

    pub async fn host_briefly(&self, server_id: Option<Id>) -> AppResult<Host> {
        tokio::time::timeout(BRIEF_WAIT, self.host(server_id))
            .await
            .map_err(|_| AppError::validation("SERVER_UNREACHABLE"))?
    }

    pub async fn owned_host(&self, organization_id: Id, server_id: Option<Id>) -> AppResult<Host> {
        self.owned(organization_id, server_id).await?;
        self.host(server_id).await
    }

    pub async fn require_ready(&self, organization_id: Id, server_id: Option<Id>) -> AppResult<()> {
        match self.owned(organization_id, server_id).await? {
            Some(server) if server.status != ServerStatus::Ready => {
                Err(AppError::conflict("SERVER_NOT_READY"))
            }
            _ => Ok(()),
        }
    }

    pub async fn shell_access(
        &self,
        organization_id: Id,
        server_id: Option<Id>,
    ) -> AppResult<Option<SshHost>> {
        let refused = || AppError::conflict("SERVER_TERMINAL_DISABLED");
        let Some(server) = self.owned(organization_id, server_id).await? else {
            let remote = self.remote.as_ref().ok_or_else(refused)?;
            let allowed = remote.repo.panel_terminal().await?;
            return allowed.then_some(None).ok_or_else(refused);
        };
        if !server.terminal_enabled {
            return Err(refused());
        }
        if server.host_key.is_none() {
            return Err(AppError::conflict("SERVER_NOT_READY"));
        }
        self.ssh(&server).await.map(Some)
    }

    pub async fn name(&self, server_id: Option<Id>) -> Option<String> {
        self.record(server_id?).await.ok().map(|server| server.name)
    }

    pub async fn placement(&self, server_id: Option<Id>) -> AppResult<Placement> {
        let Some(id) = server_id else {
            return Ok(Placement {
                proxy_enabled: self.local.proxy.enabled(),
                address: None,
            });
        };
        let server = self.record(id).await?;
        Ok(Placement {
            proxy_enabled: server.proxy_enabled,
            address: server.address,
        })
    }

    pub async fn ssh(&self, server: &ServerRecord) -> AppResult<SshHost> {
        let remote = self.remote.as_ref().ok_or_else(not_found)?;
        let key = remote
            .repo
            .ssh_key(server.organization_id, server.ssh_key_id)
            .await?
            .ok_or_else(|| AppError::not_found("SSH_KEY_NOT_FOUND"))?;
        let opened = remote.secrets.decrypt(&key.private_enc)?;
        let private_key = std::str::from_utf8(&opened).map_err(AppError::internal)?;
        Ok(remote.pool.host(SshTarget {
            id: server.id,
            host: server.host.clone(),
            port: server.port,
            username: server.username.clone(),
            private_key: Zeroizing::new(private_key.to_owned()),
            host_key: server.host_key.clone(),
        }))
    }

    pub async fn connect(&self, server: &ServerRecord) -> AppResult<Host> {
        if server.host_key.is_none() {
            return Err(AppError::conflict("SERVER_NOT_READY"));
        }
        let ssh = self.ssh(server).await?;
        Ok(Host {
            server_id: Some(server.id),
            docker: ssh.docker().await?,
            proxy: if server.proxy_enabled {
                ProxyRoutes::Remote(ssh.clone())
            } else {
                ProxyRoutes::Disabled
            },
            ssh: Some(ssh),
        })
    }

    pub fn disconnect(&self, server_id: Id) {
        if let Some(remote) = &self.remote {
            remote.pool.forget(server_id);
        }
    }

    async fn owned(
        &self,
        organization_id: Id,
        server_id: Option<Id>,
    ) -> AppResult<Option<ServerRecord>> {
        let Some(id) = server_id else {
            self.require_panel_owner(organization_id).await?;
            return Ok(None);
        };
        let server = self.record(id).await?;
        if server.organization_id == organization_id {
            Ok(Some(server))
        } else {
            Err(not_found())
        }
    }

    async fn require_panel_owner(&self, organization_id: Id) -> AppResult<()> {
        match &self.remote {
            Some(remote) if !remote.teams.owns_panel(organization_id).await? => {
                Err(AppError::forbidden().with_param("reason", "PANEL_ORGANIZATION_ONLY"))
            }
            _ => Ok(()),
        }
    }

    async fn record(&self, id: Id) -> AppResult<ServerRecord> {
        let remote = self.remote.as_ref().ok_or_else(not_found)?;
        remote.repo.server(id).await?.ok_or_else(not_found)
    }
}
