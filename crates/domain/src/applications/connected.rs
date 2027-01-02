use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};

use super::model::{Source, SourceInput};
use super::service::ApplicationService;
use super::source::validate_source;
use crate::active_work::stop_active_work;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::git_connections::HookState;

fn connection_of(record: &ApplicationRecord) -> Option<(Id, &str)> {
    match &record.source {
        SourceRecord::Git(git) => git.connection_id.map(|id| (id, git.url.as_str())),
        SourceRecord::Image(_) | SourceRecord::Compose(_) => None,
    }
}

fn not_connected() -> AppError {
    AppError::validation("GIT_CONNECTION_NOT_USED")
}

impl ApplicationService {
    pub(super) async fn checked_source(
        &self,
        principal: &Principal,
        input: &SourceInput,
    ) -> AppResult<Source> {
        let source = validate_source(input)?;
        if let Source::Git(git) = &source
            && let Some(id) = git.connection_id
        {
            self.connections
                .check_source(principal.organization_id, id, &git.url)
                .await?;
        }
        Ok(source)
    }

    pub(super) async fn connect_pushes(&self, record: &ApplicationRecord) {
        let Some((id, url)) = connection_of(record) else {
            return;
        };
        if let Err(error) = self.connections.ensure_hook(id, url).await {
            tracing::warn!(code = error.code(), application = %record.id, "repository webhook not added");
        }
    }

    pub async fn repository_hook(&self, principal: &Principal, id: Id) -> AppResult<HookState> {
        let record = self.owned(principal, id).await?;
        let (connection, url) = connection_of(&record).ok_or_else(not_connected)?;
        self.connections.hook_state(connection, url).await
    }

    pub async fn add_repository_hook(&self, actor: Actor<'_>, id: Id) -> AppResult<HookState> {
        actor.principal.require(Role::Developer)?;
        let record = self.owned(actor.principal, id).await?;
        let (connection, url) = connection_of(&record).ok_or_else(not_connected)?;
        let state = self.connections.ensure_hook(connection, url).await?;
        self.changed(actor, "application.repository_hook_added", &record)
            .await;
        Ok(state)
    }

    pub(super) async fn remove_previews(&self, principal: &Principal, id: Id) -> AppResult<()> {
        for preview in self
            .repo
            .list_previews(principal.organization_id, id)
            .await?
        {
            stop_active_work(self.jobs.as_ref(), &preview.id.to_string()).await?;
            self.runtime.teardown(&preview, true).await?;
            self.repo.delete(preview.id).await?;
        }
        Ok(())
    }
}
