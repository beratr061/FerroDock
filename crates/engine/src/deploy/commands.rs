use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_db::deployments::{DeploySettings, DeploymentKind};
use ferrodock_infra::docker::{AttendedCommand, AttendedEnd, WorkloadSpec};

use super::artifact::Job;

const POST_DEPLOY_TIMEOUT: Duration = Duration::from_secs(600);

impl Job<'_> {
    pub async fn deploy_settings(&self) -> AppResult<DeploySettings> {
        self.ctx
            .deployments
            .settings(self.application.settings_id())
            .await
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
        let command = AttendedCommand {
            container,
            script: command,
            run_id: self.deployment.id,
            timeout: POST_DEPLOY_TIMEOUT,
        };
        let outcome = self
            .ctx
            .docker
            .run_attended(command, self.log, self.cancel)
            .await;
        let problem = match outcome {
            Ok(AttendedEnd::Exited(0)) => return,
            Ok(AttendedEnd::Exited(code)) => format!("exit code {code}"),
            Ok(AttendedEnd::TimedOut) => "time limit reached".to_owned(),
            Err(error) => error.code().to_owned(),
        };
        let note = format!("Post-deploy command failed ({problem}); the new version stays live");
        self.log.step(&note).await;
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
