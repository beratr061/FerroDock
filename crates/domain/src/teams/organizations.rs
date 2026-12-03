use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::records::OrganizationRecord;
use serde_json::json;

use super::members::TeamService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::text::{clean_name, slugify};

impl TeamService {
    pub async fn create_organization(&self, actor: Actor<'_>, name: &str) -> AppResult<Id> {
        actor.principal.require_panel(Role::Owner)?;
        let name = clean_name(name, "ORGANIZATION_NAME_INVALID")?;
        let id = Id::new();
        let metadata = json!({ "name": name });
        let organization = OrganizationRecord {
            id,
            slug: slugify(&name),
            name,
        };
        self.repo
            .create_organization(organization, actor.principal.user_id)
            .await
            .map_err(|error| {
                if error.code() == "ALREADY_EXISTS" {
                    AppError::conflict("ORGANIZATION_EXISTS")
                } else {
                    error
                }
            })?;
        self.audit
            .change(actor, "organization.created", id, metadata)
            .await;
        Ok(id)
    }

    pub async fn rename_organization(&self, actor: Actor<'_>, name: &str) -> AppResult<()> {
        actor.principal.require(Role::Owner)?;
        let name = clean_name(name, "ORGANIZATION_NAME_INVALID")?;
        let id = actor.principal.organization_id;
        self.repo.rename_organization(id, &name).await?;
        self.audit
            .change(actor, "organization.updated", id, json!({ "name": name }))
            .await;
        Ok(())
    }

    pub async fn delete_organization(&self, actor: Actor<'_>) -> AppResult<()> {
        actor.principal.require(Role::Owner)?;
        let id = actor.principal.organization_id;
        if !self.repo.delete_empty_organization(id).await? {
            return Err(AppError::conflict("ORGANIZATION_NOT_EMPTY"));
        }
        Ok(())
    }

    pub async fn require_resource(&self, principal: &Principal, resource_id: Id) -> AppResult<()> {
        let project_id = self.repo.project_of(resource_id).await?;
        principal.require_project(project_id)
    }
}
