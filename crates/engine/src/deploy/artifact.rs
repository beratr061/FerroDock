use ferrodock_core::{AppError, AppResult};
use ferrodock_db::applications::{ApplicationRecord, GitSourceRecord, SourceRecord};
use ferrodock_db::deployments::{DeploymentArtifact, DeploymentKind, DeploymentRecord};
use ferrodock_domain::applications::GitSecrets;
use ferrodock_domain::variables::EffectiveVariables;
use ferrodock_infra::deploy_log::DeployLog;
use ferrodock_infra::docker::{
    ComposeTarget, ComposeUp, compose_directory, compose_up, remove_stack_files,
};
use ferrodock_infra::git::{CheckoutSpec, checkout, contained_path};
use tokio_util::sync::CancellationToken;

use super::context::{DeployContext, Names};

pub enum Prepared {
    Image(DeploymentArtifact),
    Compose(DeploymentArtifact),
}

pub struct Job<'a> {
    pub ctx: &'a DeployContext,
    pub application: &'a ApplicationRecord,
    pub deployment: &'a DeploymentRecord,
    pub names: &'a Names,
    pub variables: &'a EffectiveVariables,
    pub rebuild: bool,
    pub log: &'a DeployLog,
    pub cancel: &'a CancellationToken,
}

impl Job<'_> {
    pub async fn prepare(&self) -> AppResult<Prepared> {
        if self.deployment.kind == DeploymentKind::Rollback {
            return self.rollback_target().await.map(Prepared::Image);
        }
        match &self.application.source {
            SourceRecord::Image(reference) => self.pull(reference).await.map(Prepared::Image),
            SourceRecord::Git(git) if git.build_kind == "compose" => {
                self.compose(git).await.map(Prepared::Compose)
            }
            SourceRecord::Git(git) => self.build(git).await.map(Prepared::Image),
        }
    }

    async fn rollback_target(&self) -> AppResult<DeploymentArtifact> {
        let missing = || AppError::validation("ROLLBACK_TARGET_UNAVAILABLE");
        let target_id = self.deployment.rollback_of.ok_or_else(missing)?;
        let target = self
            .ctx
            .deployments
            .find(target_id)
            .await?
            .ok_or_else(missing)?;
        let image_id = target
            .image_id
            .filter(|_| target.application_id == self.application.id);
        let image_id = image_id.ok_or_else(missing)?;
        self.ctx
            .docker
            .image_id(&image_id)
            .await
            .map_err(|_| missing())?;
        self.log
            .step(&format!("Rolling back to deployment {}", target.id))
            .await;
        Ok(DeploymentArtifact {
            commit_sha: target.commit_sha,
            image_ref: target.image_ref.unwrap_or_else(|| image_id.clone()),
            image_id,
        })
    }

    async fn pull(&self, reference: &str) -> AppResult<DeploymentArtifact> {
        self.ctx
            .docker
            .pull_image(reference, self.log, self.cancel)
            .await?;
        Ok(DeploymentArtifact {
            commit_sha: None,
            image_ref: reference.to_owned(),
            image_id: self.ctx.docker.image_id(reference).await?,
        })
    }

    pub async fn fetch(
        &self,
        git: &GitSourceRecord,
        destination: &std::path::Path,
    ) -> AppResult<String> {
        let vault = (self.ctx.applications.as_ref(), &self.ctx.secrets);
        let secrets = GitSecrets::open(vault, &self.ctx.connections, self.application).await?;
        let known_hosts = self.ctx.known_hosts();
        let spec = CheckoutSpec {
            access: secrets.access(&git.url, &known_hosts),
            branch: self.deployment.git_tag.as_ref().unwrap_or(&git.branch),
            is_tag: self.deployment.git_tag.is_some(),
            destination,
            submodules: git.options.submodules,
        };
        let commit = checkout(spec, self.log, self.cancel).await?;
        self.log.line(&format!("Checked out {commit}")).await;
        Ok(commit)
    }

    async fn compose(&self, git: &GitSourceRecord) -> AppResult<DeploymentArtifact> {
        let directory = compose_directory(&self.ctx.data_dir, self.application.id);
        let panel = &self.ctx.fleet.panel().docker;
        remove_stack_files(panel, None, &directory).await?;
        let commit = self.fetch(git, &directory).await?;
        let project = self.names.compose_project();
        let compose = ComposeUp {
            project: &project,
            variables: &self.variables.all,
            file: &contained_path(&directory, &git.build_path)?,
            directory: &directory,
            application_id: self.application.id,
            trusted: self.application.compose_trusted,
            isolated: git.options.isolated,
        };
        let target = ComposeTarget {
            panel,
            docker: &self.ctx.docker,
            ssh: self.ctx.ssh.as_ref(),
        };
        compose_up(target, compose, self.log, self.cancel).await?;
        Ok(DeploymentArtifact {
            image_ref: format!("compose:{project}"),
            image_id: commit.clone(),
            commit_sha: Some(commit),
        })
    }
}
