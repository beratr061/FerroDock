use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeKind};
use ferrodock_core::{AppResult, Id};
use ferrodock_db::servers::{ServerRecord, ServerStatus};

use super::provision::refused;
use super::service::ServerService;

const CONNECTION_ERRORS: &[&str] = &[
    "DOCKER_UNAVAILABLE",
    "SERVER_DOCKER_REFUSED",
    "SERVER_HOST_KEY_CHANGED",
    "SERVER_LOGIN_REFUSED",
    "SERVER_UNREACHABLE",
];

fn lost_connection(server: &ServerRecord) -> bool {
    server.status == ServerStatus::Failed
        && server
            .error_code
            .as_deref()
            .is_some_and(|code| CONNECTION_ERRORS.contains(&code))
}

impl ServerService {
    pub async fn watched(&self) -> AppResult<Vec<ServerRecord>> {
        self.parts.repo.watched_servers().await
    }

    pub async fn settle_interrupted(&self) -> AppResult<()> {
        let repo = &self.parts.repo;
        repo.fail_interrupted_setups("SERVER_SETUP_INTERRUPTED")
            .await
    }

    pub async fn connection_lost(&self, id: Id, error_code: &str) -> AppResult<()> {
        let found = self.parts.repo.server(id).await?;
        let Some(server) = found.filter(|server| server.status == ServerStatus::Ready) else {
            return Ok(());
        };
        let check = refused(error_code);
        self.parts.repo.record_check(id, check).await?;
        let organization_id = Some(server.organization_id);
        let notice = Notice::new(NoticeKind::ServerUnreachable, organization_id, server.name)
            .error(Some(error_code.to_owned()))
            .link(format!("/servers/{id}"));
        self.parts.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }

    pub async fn connection_regained(&self, id: Id) -> AppResult<()> {
        match self.parts.repo.server(id).await? {
            Some(server) if lost_connection(&server) => self.recheck(&server).await,
            _ => Ok(()),
        }
    }
}
