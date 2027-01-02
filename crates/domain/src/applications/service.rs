use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationFields, ApplicationRecord, NewApplication};
use ferrodock_db::{ApplicationRepo, JobQueue};
use serde_json::{Value, json};

use super::keys::{needs_deploy_key, new_deploy_key, settle_deploy_key};
use super::model::{Application, ApplicationUpdate, NewApplicationInput};
use super::parts::ApplicationServiceParts;
use super::runtime::Runtime;
use super::source::{parse_strategy, to_record};
use crate::active_work::stop_active_work;
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::domains::is_compose;
use crate::git_connections::GitConnections;
use crate::text::{clean_description, clean_name, slugify};

#[derive(Clone)]
pub struct ApplicationService {
    pub(super) repo: Arc<dyn ApplicationRepo>,
    pub(super) secrets: SecretBox,
    audit: AuditLog,
    pub(super) runtime: Runtime,
    pub(super) connections: GitConnections,
    pub(super) jobs: Arc<dyn JobQueue>,
}

impl std::fmt::Debug for ApplicationService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApplicationService")
    }
}

fn already_exists(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("APPLICATION_EXISTS")
    } else {
        error
    }
}

impl ApplicationService {
    pub fn new(parts: ApplicationServiceParts) -> Self {
        Self {
            repo: parts.repo,
            secrets: parts.secrets,
            audit: parts.audit,
            runtime: parts.runtime,
            connections: parts.connections,
            jobs: parts.jobs,
        }
    }

    pub async fn list(&self, principal: &Principal, project_id: Id) -> AppResult<Vec<Application>> {
        let records = self
            .repo
            .list_for_project(principal.organization_id, project_id)
            .await?;
        records.into_iter().map(Application::try_from).collect()
    }

    pub async fn get(&self, principal: &Principal, id: Id) -> AppResult<Application> {
        self.owned(principal, id).await?.try_into()
    }

    pub async fn create(
        &self,
        actor: Actor<'_>,
        environment_id: Id,
        input: NewApplicationInput,
    ) -> AppResult<Application> {
        actor.principal.require(Role::Developer)?;
        self.repo
            .environment_project(actor.principal.organization_id, environment_id)
            .await?
            .ok_or_else(|| AppError::not_found("ENVIRONMENT_NOT_FOUND"))?;
        let name = clean_name(&input.name, "APPLICATION_NAME_INVALID")?;
        let slug = slugify(&name);
        let source = self.checked_source(actor.principal, &input.source).await?;
        let fields = ApplicationFields {
            description: clean_description(input.description.as_deref().unwrap_or_default())?,
            deploy_key: settle_deploy_key(&self.secrets, &source, &slug, None)?,
            source: to_record(&source),
            strategy: input.strategy.unwrap_or_default().as_str().to_owned(),
            name,
        };
        self.runtime
            .fleet
            .require_ready(actor.principal.organization_id, input.server_id)
            .await?;
        let application = NewApplication {
            id: Id::new(),
            server_id: input.server_id,
            environment_id,
            slug,
            fields,
        };
        let record = self
            .repo
            .create(application)
            .await
            .map_err(already_exists)?;
        self.changed(actor, "application.created", &record).await;
        self.connect_pushes(&record).await;
        record.try_into()
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        update: ApplicationUpdate,
    ) -> AppResult<Application> {
        actor.principal.require(Role::Developer)?;
        let current = self.owned(actor.principal, id).await?;
        let source = match &update.source {
            Some(input) => self.checked_source(actor.principal, input).await?,
            None => Application::try_from(current.clone())?.source,
        };
        let fields = ApplicationFields {
            name: match update.name {
                Some(name) => clean_name(&name, "APPLICATION_NAME_INVALID")?,
                None => current.name,
            },
            description: match update.description {
                Some(description) => clean_description(&description)?,
                None => current.description,
            },
            deploy_key: settle_deploy_key(
                &self.secrets,
                &source,
                &current.slug,
                current.deploy_key,
            )?,
            source: to_record(&source),
            strategy: match update.strategy {
                Some(strategy) => strategy.as_str().to_owned(),
                None => parse_strategy(&current.strategy)?.as_str().to_owned(),
            },
        };
        let source_changed = fields.source != current.source;
        let record = self.repo.update(id, fields).await?;
        self.changed(actor, "application.updated", &record).await;
        if source_changed {
            self.connect_pushes(&record).await;
        }
        if source_changed && record.compose_trusted && actor.principal.role != Role::Owner {
            return self.set_compose_trusted(actor, id, false).await;
        }
        record.try_into()
    }

    pub async fn set_compose_trusted(
        &self,
        actor: Actor<'_>,
        id: Id,
        trusted: bool,
    ) -> AppResult<Application> {
        actor.principal.require(if trusted {
            Role::Owner
        } else {
            Role::Developer
        })?;
        let current = self.owned(actor.principal, id).await?;
        if trusted && !is_compose(&current) {
            return Err(AppError::validation("COMPOSE_TRUST_NOT_APPLICABLE"));
        }
        self.repo.set_compose_trusted(id, trusted).await?;
        let action = if trusted {
            "application.compose_trusted"
        } else {
            "application.compose_untrusted"
        };
        self.changed(actor, action, &current).await;
        self.get(actor.principal, id).await
    }

    pub async fn rotate_deploy_key(&self, actor: Actor<'_>, id: Id) -> AppResult<Application> {
        actor.principal.require(Role::Developer)?;
        let current = self.owned(actor.principal, id).await?;
        let application = Application::try_from(current.clone())?;
        if !needs_deploy_key(&application.source)? {
            return Err(AppError::validation("DEPLOY_KEY_NOT_APPLICABLE"));
        }
        let fields = ApplicationFields {
            deploy_key: Some(new_deploy_key(&self.secrets, &current.slug)?),
            name: current.name,
            description: current.description,
            source: current.source,
            strategy: current.strategy,
        };
        let record = self.repo.update(id, fields).await?;
        self.changed(actor, "application.deploy_key_rotated", &record)
            .await;
        record.try_into()
    }

    pub async fn delete(&self, actor: Actor<'_>, id: Id, remove_data: bool) -> AppResult<()> {
        actor.principal.require(Role::Admin)?;
        let current = self.owned(actor.principal, id).await?;
        self.remove_previews(actor.principal, id).await?;
        stop_active_work(self.jobs.as_ref(), &id.to_string()).await?;
        self.runtime.teardown(&current, remove_data).await?;
        if !self.repo.delete(id).await? {
            return Err(AppError::not_found("APPLICATION_NOT_FOUND"));
        }
        self.changed(actor, "application.deleted", &current).await;
        Ok(())
    }

    pub(super) async fn owned(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<ApplicationRecord> {
        self.repo
            .find(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }

    pub(super) async fn changed(
        &self,
        actor: Actor<'_>,
        action: &'static str,
        record: &ApplicationRecord,
    ) {
        let metadata: Value = json!({
            "environment_id": record.environment_id,
            "slug": record.slug,
        });
        self.audit.change(actor, action, record.id, metadata).await;
    }
}
