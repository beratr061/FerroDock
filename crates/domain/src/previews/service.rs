use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_db::deployments::DeploymentRecord;
use ferrodock_db::domains::DomainRecord;
use ferrodock_db::previews::PreviewRecord;
use ferrodock_db::{ApplicationRepo, DomainRepo, PreviewRepo};
use serde_json::json;

use super::removal::PreviewRemover;
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::deployments::DeploymentService;
use crate::domains::DomainService;

#[derive(Debug)]
pub struct Preview {
    pub record: PreviewRecord,
    pub branch: String,
    pub url: Option<String>,
    pub last_deployment: Option<DeploymentRecord>,
}

#[derive(Clone)]
pub struct PreviewParts {
    pub previews: Arc<dyn PreviewRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub domain_repo: Arc<dyn DomainRepo>,
    pub domains: DomainService,
    pub deployments: DeploymentService,
    pub remover: PreviewRemover,
}

impl std::fmt::Debug for PreviewParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreviewParts")
    }
}

#[derive(Debug, Clone)]
pub struct PreviewService {
    pub(super) parts: PreviewParts,
    pub(super) audit: AuditLog,
}

pub(super) fn address_of(domain: &DomainRecord) -> String {
    let scheme = if domain.https { "https" } else { "http" };
    format!("{scheme}://{}", domain.host)
}

impl PreviewService {
    pub fn new(parts: PreviewParts, audit: AuditLog) -> Self {
        Self { parts, audit }
    }

    pub async fn list(&self, principal: &Principal, parent_id: Id) -> AppResult<Vec<Preview>> {
        self.find(principal.organization_id, parent_id).await?;
        let mut previews = Vec::new();
        for record in self.parts.previews.previews(parent_id).await? {
            let id = record.application_id;
            let application = self.find(principal.organization_id, id).await?;
            let domains = self.parts.domain_repo.list(id).await?;
            let deployments = self.parts.deployments.list(principal, id).await?;
            previews.push(Preview {
                branch: match application.source {
                    SourceRecord::Git(git) => git.branch,
                    SourceRecord::Image(_) | SourceRecord::Compose(_) => String::new(),
                },
                url: domains.first().map(address_of),
                last_deployment: deployments.into_iter().next(),
                record,
            });
        }
        Ok(previews)
    }

    pub async fn remove(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let organization_id = actor.principal.organization_id;
        let application = self.find(organization_id, id).await?;
        let preview = self.parts.previews.preview(id).await?;
        let preview = preview.ok_or_else(|| AppError::not_found("PREVIEW_NOT_FOUND"))?;
        self.parts
            .remover
            .schedule(organization_id, &application)
            .await?;
        let metadata = json!({ "number": preview.number, "parent_id": preview.parent_id });
        self.audit
            .change(actor, "preview.removed", id, metadata)
            .await;
        Ok(())
    }

    pub(super) async fn find(&self, organization_id: Id, id: Id) -> AppResult<ApplicationRecord> {
        self.parts
            .applications
            .find(organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }
}
