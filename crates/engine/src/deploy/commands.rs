use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_db::deployments::{DeploySettings, DeploymentKind};
use ferrodock_infra::docker::WorkloadSpec;

use super::artifact::Job;

const POST_DEPLOY_TIMEOUT: Duration = Duration::from_secs(600);

impl Job<'_> {
    pub async fn deploy_settings(&self) -> AppResult<DeploySettings> {
        self.ctx.deployments.settings(self.application.id).await
    }

    pub async fn run_pre_deploy(
        &self,
        spec: &WorkloadSpec,
        rules: &DeploySettings,
    ) -> AppResult<()> {
        let Some(command) = &rules.pre_deploy_command else {
            return Ok(());
        };
        if self.deployment.kind == DeploymentKind::Rollback {
            self.log.step("Rollback: deploy commands are skipped").await;
            return Ok(());
        }
        self.log
            .step("Running the pre-deploy command in the new image")
            .await;
        self.ctx
            .docker
            .run_release_task(spec, command, self.log, self.cancel)
            .await
    }

    pub async fn run_post_deploy(&self, container: &str, rules: &DeploySettings) {
        let Some(command) = &rules.post_deploy_command else {
            return;
        };
        if self.deployment.kind == DeploymentKind::Rollback {
            return;
        }
        self.log.step("Running the post-deploy command").await;
        let limits = (POST_DEPLOY_TIMEOUT, self.cancel);
        let outcome = self
            .ctx
            .docker
            .run_in_workload(container, command, self.log, limits)
            .await;
        if let Err(error) = outcome {
            let note = format!(
                "Post-deploy command failed ({}); the new version stays live",
                error.code()
            );
            self.log.step(&note).await;
        }
    }

    pub async fn drain(&self, rules: &DeploySettings) {
        let pause = Duration::from_secs(u64::from(rules.drain_seconds));
        if pause.is_zero() {
            return;
        }
        let note = format!(
            "Letting open requests finish for {} seconds",
            rules.drain_seconds
        );
        self.log.step(&note).await;
        tokio::select! {
            () = self.cancel.cancelled() => {}
            () = tokio::time::sleep(pause) => {}
        }
    }
}
