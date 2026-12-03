use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationFields, ApplicationRecord, NewApplication};
use ferrodock_db::{ApplicationRepo, OrganizingRepo};
use serde_json::json;

use crate::applications::Application;
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::deployments::DeploymentService;
use crate::text::{clean_name, slugify};

#[derive(Clone)]
pub struct OrganizingRepos {
    pub organizing: Arc<dyn OrganizingRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
}

impl std::fmt::Debug for OrganizingRepos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OrganizingRepos")
    }
}

#[derive(Debug, Clone)]
pub struct CopyTarget {
    pub environment_id: Id,
    pub name: String,
}

#[derive(Clone)]
pub struct OrganizingService {
    pub(super) repos: OrganizingRepos,
    pub(super) deployments: DeploymentService,
    pub(super) audit: AuditLog,
}

impl std::fmt::Debug for OrganizingService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OrganizingService")
    }
}

pub(super) fn taken(code: &'static str) -> impl FnOnce(AppError) -> AppError {
    move |error| {
        if error.code() == "ALREADY_EXISTS" {
            AppError::conflict(code)
        } else {
            error
        }
    }
}

impl OrganizingRepos {
    pub(super) async fn reachable_environment(
        &self,
        principal: &Principal,
        environment_id: Id,
    ) -> AppResult<()> {
        let project = self
            .applications
            .environment_project(principal.organization_id, environment_id)
            .await?
            .ok_or_else(|| AppError::not_found("ENVIRONMENT_NOT_FOUND"))?;
        principal.require_project(Some(project))
    }
}

impl OrganizingService {
    pub fn new(repos: OrganizingRepos, deployments: DeploymentService, audit: AuditLog) -> Self {
        Self {
            repos,
            deployments,
            audit,
        }
    }

    pub(super) async fn owned(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<ApplicationRecord> {
        principal.require(Role::Developer)?;
        self.repos
            .applications
            .find(principal.organization_id, id)
            .await?
            .filter(|application| application.preview_of.is_none())
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }

    pub async fn clone_application(
        &self,
        actor: Actor<'_>,
        id: Id,
        target: CopyTarget,
    ) -> AppResult<Application> {
        let source = self.owned(actor.principal, id).await?;
        self.repos
            .reachable_environment(actor.principal, target.environment_id)
            .await?;
        let name = clean_name(&target.name, "APPLICATION_NAME_INVALID")?;
        let copy = NewApplication {
            id: Id::new(),
            environment_id: target.environment_id,
            server_id: source.server_id,
            slug: slugify(&name),
            fields: ApplicationFields {
                name,
                description: source.description,
                source: source.source,
                deploy_key: source.deploy_key,
                strategy: source.strategy,
            },
        };
        let record = self
            .repos
            .organizing
            .clone_application(id, copy)
            .await
            .map_err(taken("APPLICATION_EXISTS"))?;
        let metadata = json!({ "source_id": id, "environment_id": target.environment_id });
        self.audit
            .change(actor, "application.cloned", record.id, metadata)
            .await;
        record.try_into()
    }

    pub async fn move_application(
        &self,
        actor: Actor<'_>,
        id: Id,
        environment_id: Id,
    ) -> AppResult<Application> {
        self.owned(actor.principal, id).await?;
        self.repos
            .reachable_environment(actor.principal, environment_id)
            .await?;
        self.repos
            .organizing
            .move_application(id, environment_id)
            .await
            .map_err(taken("APPLICATION_EXISTS"))?;
        let metadata = json!({ "environment_id": environment_id });
        self.audit
            .change(actor, "application.moved", id, metadata)
            .await;
        self.owned(actor.principal, id).await?.try_into()
    }
}
