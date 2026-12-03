use ferrodock_core::{AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::deployments::DeploymentArtifact;

use ferrodock_infra::docker::DockerEngine;

use super::DeployHandler;

impl DeployHandler {
    pub(super) async fn record(
        &self,
        deployment_id: Id,
        delivered: AppResult<DeploymentArtifact>,
    ) -> AppResult<String> {
        let artifact = delivered?;
        let current = artifact.image_ref.clone();
        self.ctx
            .deployments
            .record_artifact(deployment_id, artifact)
            .await?;
        Ok(current)
    }

    pub(super) async fn clean_up(
        &self,
        docker: &DockerEngine,
        application: &ApplicationRecord,
        current: Option<&String>,
    ) {
        let Ok(kept) = self.kept_images(application, current).await else {
            return;
        };
        let Ok(built) = docker.built_images(&application.id.to_string()).await else {
            return;
        };
        for image in built.iter().filter(|image| !kept.contains(image)) {
            docker.remove_image(image).await;
        }
        let reclaimed = docker.prune_unused().await;
        if reclaimed > 0 {
            tracing::info!(reclaimed, "removed unused images and build cache");
        }
    }

    async fn kept_images(
        &self,
        application: &ApplicationRecord,
        current: Option<&String>,
    ) -> AppResult<Vec<String>> {
        let deployments = &self.ctx.deployments;
        let successful = deployments.successful(application.id).await?;
        let rules = deployments.settings(application.settings_id()).await?;
        let references = successful
            .into_iter()
            .filter_map(|deployment| deployment.image_ref);
        Ok(current
            .cloned()
            .into_iter()
            .chain(references)
            .take(usize::from(rules.kept_images))
            .collect())
    }
}
