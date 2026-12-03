mod control;
mod host;
mod live;
mod registry;
mod replay;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ApplicationRepo;
use ferrodock_infra::docker::{ShellInput, ShellOutput, ShellSize, ShellTarget};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::audit::{Actor, AuditLog, AuditRecord};
use crate::auth::{Principal, Role};
use crate::servers::{Fleet, Host};

pub use live::{Attachment, LiveSession, ShellExit, TerminalEvent};
pub use registry::MAX_SESSIONS_PER_USER;

use self::control::ShellControl;
use self::live::Owner;
use self::registry::{SessionRegistry, new_session_id};

#[derive(Clone)]
pub struct TerminalService {
    fleet: Fleet,
    applications: Arc<dyn ApplicationRepo>,
    audit: AuditLog,
    sessions: SessionRegistry,
}

impl std::fmt::Debug for TerminalService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TerminalService")
    }
}

impl TerminalService {
    pub fn new(fleet: Fleet, applications: Arc<dyn ApplicationRepo>, audit: AuditLog) -> Self {
        Self {
            fleet,
            applications,
            audit,
            sessions: SessionRegistry::default(),
        }
    }

    async fn authorize(
        &self,
        actor: Actor<'_>,
        host: &Host,
        target: &ShellTarget,
    ) -> AppResult<Option<Id>> {
        let Some(label) = &target.application_id else {
            actor.principal.require(Role::Admin)?;
            return Ok(None);
        };
        actor.principal.require(Role::Developer)?;
        let not_found = || AppError::not_found("CONTAINER_NOT_FOUND");
        let id = Uuid::parse_str(label)
            .map(Id::from)
            .map_err(|_| not_found())?;
        let application = self
            .applications
            .find(actor.principal.organization_id, id)
            .await?
            .filter(|application| application.server_id == host.server_id)
            .ok_or_else(not_found)?;
        actor
            .principal
            .require_project(Some(application.project_id))?;
        Ok(Some(id))
    }

    pub async fn open(
        &self,
        actor: Actor<'_>,
        (server_id, reference): (Option<Id>, &str),
        size: ShellSize,
    ) -> AppResult<Attachment> {
        actor.principal.require(Role::Developer)?;
        let organization_id = actor.principal.organization_id;
        let host = self.fleet.owned_host(organization_id, server_id).await?;
        let target = host.docker.shell_target(reference).await?;
        let application_id = self.authorize(actor, &host, &target).await?;
        self.sessions.reserve(actor.principal.user_id)?;
        let shell = host.docker.open_shell(&target, size).await?;
        let control = ShellControl::Container {
            docker: Box::new(host.docker),
            exec_id: shell.exec_id,
            _host: None,
        };
        let attachment = self.start(actor.principal, control, shell.input, shell.output);
        let record = AuditRecord {
            action: "terminal.opened",
            resource_type: "container",
            resource_id: application_id,
            metadata: json!({ "container": target.container_id }),
            ip_address: actor.ip_address,
        };
        self.audit.record(actor.principal, record).await;
        Ok(attachment)
    }

    fn start(
        &self,
        principal: &Principal,
        control: ShellControl,
        input: ShellInput,
        output: ShellOutput,
    ) -> Attachment {
        let owner = Owner {
            user_id: principal.user_id,
            organization_id: principal.organization_id,
        };
        let session = LiveSession::new(new_session_id(), owner, control, input);
        let attachment = session.attach();
        tokio::spawn(session.clone().pump(output));
        self.sessions.insert(session);
        attachment
    }

    pub fn resume(&self, principal: &Principal, session_id: &str) -> AppResult<Attachment> {
        let session =
            self.sessions
                .find(session_id, principal.user_id, principal.organization_id)?;
        Ok(session.attach())
    }

    pub async fn write(&self, session: &LiveSession, bytes: &[u8]) -> AppResult<()> {
        let mut input = session.input.lock().await;
        input.write_all(bytes).await.map_err(AppError::internal)?;
        input.flush().await.map_err(AppError::internal)
    }

    pub async fn resize(&self, session: &LiveSession, size: ShellSize) -> AppResult<()> {
        session.control.resize(size).await
    }
}
