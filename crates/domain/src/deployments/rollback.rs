use std::collections::HashSet;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::deployments::{DeploymentKind, DeploymentRecord};
use ferrodock_db::jobs::JobStatus;

use super::service::{DeploymentService, Trigger};
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::servers::Fleet;

const STACK_PREFIX: &str = "compose:";

fn reusable_image(deployment: &DeploymentRecord) -> Option<&str> {
    let single_image = deployment
        .image_ref
        .as_deref()
        .is_some_and(|reference| !reference.starts_with(STACK_PREFIX));
    deployment
        .image_id
        .as_deref()
        .filter(|_| single_image && deployment.status == JobStatus::Succeeded)
}

impl DeploymentService {
    pub async fn rollback_targets(
        &self,
        fleet: &Fleet,
        principal: &Principal,
        application_id: Id,
    ) -> AppResult<HashSet<Id>> {
        let application = self.owned_application(principal, application_id).await?;
        let successful = self.repos.deployments.successful(application_id).await?;
        let earlier: Vec<(Id, &str)> = successful
            .iter()
            .skip(1)
            .filter_map(|deployment| Some((deployment.id, reusable_image(deployment)?)))
            .collect();
        if earlier.is_empty() {
            return Ok(HashSet::new());
        }
        let present = match fleet.host_briefly(application.server_id).await {
            Ok(host) => host.docker.present_images().await,
            Err(error) => Err(error),
        };
        let present = present.unwrap_or_else(|error| {
            tracing::warn!(code = error.code(), "images for rollback unavailable");
            HashSet::new()
        });
        Ok(earlier
            .into_iter()
            .filter(|(_, image)| present.contains(*image))
            .map(|(id, _)| id)
            .collect())
    }

    pub async fn rollback(&self, actor: Actor<'_>, target_id: Id) -> AppResult<DeploymentRecord> {
        actor.principal.require(Role::Developer)?;
        let target = self.get(actor.principal, target_id).await?;
        if reusable_image(&target).is_none() {
            return Err(AppError::validation("ROLLBACK_TARGET_UNAVAILABLE"));
        }
        let application = self
            .owned_application(actor.principal, target.application_id)
            .await?;
        let trigger = Trigger {
            organization_id: actor.principal.organization_id,
            created_by: Some(actor.principal.user_id),
            application_id: target.application_id,
            server_id: application.server_id,
            commit: target.commit_sha,
            tag: target.git_tag,
            rebuild: false,
        };
        self.enqueue(actor, trigger, DeploymentKind::Rollback, Some(target.id))
            .await
    }
}
