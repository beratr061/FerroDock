use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::EventBus;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ServerRepo;
use ferrodock_db::servers::{ServerRecord, ServerStatus};
use serde_json::{Value, json};
use time::OffsetDateTime;

use super::fleet::Fleet;
use super::input::{self, ServerInput};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::text::clean_name;

const MAX_SERVERS: usize = 50;

pub struct ServerParts {
    pub repo: Arc<dyn ServerRepo>,
    pub secrets: SecretBox,
    pub audit: AuditLog,
    pub fleet: Fleet,
    pub events: Arc<dyn EventBus>,
    pub data_dir: PathBuf,
}

impl std::fmt::Debug for ServerParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ServerParts")
    }
}

#[derive(Debug, Clone)]
pub struct ServerService {
    pub(super) parts: Arc<ServerParts>,
}

fn name_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("SERVER_EXISTS")
    } else {
        error
    }
}

fn describe(server: &ServerRecord) -> Value {
    json!({ "name": server.name, "host": server.host, "terminal": server.terminal_enabled })
}

fn new_server(organization_id: Id, input: &ServerInput) -> ServerRecord {
    ServerRecord {
        id: Id::new(),
        organization_id,
        name: String::new(),
        host: String::new(),
        port: input.port,
        username: String::new(),
        ssh_key_id: input.ssh_key_id,
        host_key: None,
        address: None,
        status: ServerStatus::New,
        error_code: None,
        report: None,
        proxy_enabled: input.proxy_enabled,
        terminal_enabled: false,
        checked_at: None,
        created_at: OffsetDateTime::now_utc(),
    }
}

fn apply(current: &ServerRecord, input: &ServerInput) -> AppResult<ServerRecord> {
    let mut server = ServerRecord {
        name: clean_name(&input.name, "SERVER_NAME_INVALID")?,
        host: input::host(&input.host)?,
        port: input::port(input.port)?,
        username: input::username(&input.username)?,
        ssh_key_id: input.ssh_key_id,
        proxy_enabled: input.proxy_enabled,
        terminal_enabled: input.terminal_enabled,
        ..current.clone()
    };
    let moved = (&server.host, server.port) != (&current.host, current.port);
    let access = (&server.username, server.ssh_key_id) != (&current.username, current.ssh_key_id);
    if moved {
        server.host_key = None;
    }
    if moved || access || server.proxy_enabled != current.proxy_enabled {
        server.status = ServerStatus::New;
    }
    Ok(server)
}

impl ServerService {
    pub fn new(parts: ServerParts) -> Self {
        Self {
            parts: Arc::new(parts),
        }
    }

    pub async fn list(&self, principal: &Principal) -> AppResult<Vec<ServerRecord>> {
        principal.require(Role::Developer)?;
        self.parts.repo.servers(principal.organization_id).await
    }

    pub async fn create(&self, actor: Actor<'_>, input: ServerInput) -> AppResult<ServerRecord> {
        actor.principal.require(Role::Owner)?;
        let organization_id = actor.principal.organization_id;
        if self.parts.repo.servers(organization_id).await?.len() >= MAX_SERVERS {
            return Err(AppError::validation("SERVER_LIMIT").with_param("max", MAX_SERVERS));
        }
        let server = apply(&new_server(organization_id, &input), &input)?;
        self.save(actor, server, "server.created").await
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: ServerInput,
    ) -> AppResult<ServerRecord> {
        actor.principal.require(Role::Owner)?;
        let current = self.idle(actor.principal, id).await?;
        self.save(actor, apply(&current, &input)?, "server.updated")
            .await
    }

    async fn save(
        &self,
        actor: Actor<'_>,
        server: ServerRecord,
        action: &'static str,
    ) -> AppResult<ServerRecord> {
        self.parts
            .repo
            .ssh_key(server.organization_id, server.ssh_key_id)
            .await?
            .ok_or_else(|| AppError::not_found("SSH_KEY_NOT_FOUND"))?;
        let (id, metadata) = (server.id, describe(&server));
        self.parts
            .repo
            .save_server(server)
            .await
            .map_err(name_taken)?;
        self.parts.audit.change(actor, action, id, metadata).await;
        self.owned(actor.principal, id).await
    }

    pub async fn trust_new_host_key(&self, actor: Actor<'_>, id: Id) -> AppResult<ServerRecord> {
        actor.principal.require(Role::Owner)?;
        let mut server = self.idle(actor.principal, id).await?;
        server.host_key = None;
        self.parts.repo.save_server(server).await?;
        self.parts
            .audit
            .change(actor, "server.host_key_reset", id, json!({}))
            .await;
        self.check(actor, id).await
    }

    pub async fn delete(&self, actor: Actor<'_>, id: Id, abandon: bool) -> AppResult<()> {
        actor.principal.require(Role::Owner)?;
        let server = self.idle(actor.principal, id).await?;
        let workloads = self.parts.repo.workload_count(id).await?;
        if workloads > 0 && !abandon {
            return Err(AppError::conflict("SERVER_IN_USE").with_param("count", workloads));
        }
        self.parts.repo.delete_server(id).await?;
        self.parts.fleet.disconnect(id);
        let mut metadata = describe(&server);
        metadata["abandoned_workloads"] = json!(workloads);
        self.parts
            .audit
            .change(actor, "server.deleted", id, metadata)
            .await;
        Ok(())
    }

    pub async fn panel_terminal(&self, principal: &Principal) -> AppResult<bool> {
        principal.require_panel(Role::Owner)?;
        self.parts.repo.panel_terminal().await
    }

    pub async fn set_panel_terminal(&self, actor: Actor<'_>, enabled: bool) -> AppResult<()> {
        actor.principal.require_panel(Role::Owner)?;
        self.parts.repo.set_panel_terminal(enabled).await?;
        let id = actor.principal.organization_id;
        let metadata = json!({ "enabled": enabled });
        self.parts
            .audit
            .change(actor, "server.panel_terminal_changed", id, metadata)
            .await;
        Ok(())
    }

    pub async fn owned(&self, principal: &Principal, id: Id) -> AppResult<ServerRecord> {
        self.parts
            .repo
            .server(id)
            .await?
            .filter(|server| server.organization_id == principal.organization_id)
            .ok_or_else(|| AppError::not_found("SERVER_NOT_FOUND"))
    }

    pub(super) async fn idle(&self, principal: &Principal, id: Id) -> AppResult<ServerRecord> {
        let server = self.owned(principal, id).await?;
        if server.status == ServerStatus::Preparing {
            return Err(AppError::conflict("SERVER_SETUP_RUNNING"));
        }
        Ok(server)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(host: &str) -> ServerInput {
        ServerInput {
            name: "web".to_owned(),
            host: host.to_owned(),
            port: 22,
            username: "root".to_owned(),
            ssh_key_id: Id::new(),
            proxy_enabled: true,
            terminal_enabled: false,
        }
    }

    #[test]
    fn moving_a_server_forgets_its_identity() -> AppResult<()> {
        let mut first = input("10.0.0.5");
        let mut server = apply(&new_server(Id::new(), &first), &first)?;
        server.status = ServerStatus::Ready;
        server.host_key = Some("ssh-ed25519 AAAA".to_owned());
        first.name = "renamed".to_owned();
        first.terminal_enabled = true;
        let renamed = apply(&server, &first)?;
        assert_eq!(renamed.status, ServerStatus::Ready);
        assert!(renamed.host_key.is_some());
        first.host = "10.0.0.6".to_owned();
        let moved = apply(&server, &first)?;
        assert_eq!((moved.status, moved.host_key), (ServerStatus::New, None));
        Ok(())
    }
}
