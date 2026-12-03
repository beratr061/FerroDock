use ferrodock_core::{AppResult, Id};
use ferrodock_infra::docker::ShellSize;
use serde_json::json;

use super::TerminalService;
use super::control::ShellControl;
use super::live::Attachment;
use crate::audit::{Actor, AuditRecord};
use crate::auth::Role;

impl TerminalService {
    pub async fn open_host(
        &self,
        actor: Actor<'_>,
        server_id: Option<Id>,
        size: ShellSize,
    ) -> AppResult<Attachment> {
        actor.principal.require(Role::Owner)?;
        self.sessions.reserve(actor.principal.user_id)?;
        let organization_id = actor.principal.organization_id;
        let attachment = match self.fleet.shell_access(organization_id, server_id).await? {
            Some(ssh) => {
                let shell = ssh.open_shell(size).await?;
                let control = ShellControl::Remote(shell.control);
                self.start(actor.principal, control, shell.input, shell.output)
            }
            None => self.open_panel(actor, size).await?,
        };
        let record = AuditRecord {
            action: "server.terminal_opened",
            resource_type: "server",
            resource_id: server_id,
            metadata: json!({ "panel": server_id.is_none() }),
            ip_address: actor.ip_address,
        };
        self.audit.record(actor.principal, record).await;
        Ok(attachment)
    }

    async fn open_panel(&self, actor: Actor<'_>, size: ShellSize) -> AppResult<Attachment> {
        let docker = self.fleet.panel().docker.clone();
        let (shell, helper) = docker.open_host_shell(size).await?;
        let control = ShellControl::Container {
            docker: Box::new(docker),
            exec_id: shell.exec_id,
            _host: Some(Box::new(helper)),
        };
        Ok(self.start(actor.principal, control, shell.input, shell.output))
    }
}
