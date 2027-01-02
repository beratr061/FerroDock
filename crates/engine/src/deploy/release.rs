use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_db::deployments::DeploymentArtifact;
use ferrodock_infra::docker::{WorkloadContainer, WorkloadSpec};
use ferrodock_infra::process::ensure_wanted;

use super::artifact::Job;
use super::storage::Storage;

const READINESS_TIMEOUT: Duration = Duration::from_secs(180);
const HEALTH_SLACK: Duration = Duration::from_secs(30);

fn readiness_timeout(spec: &WorkloadSpec) -> Duration {
    spec.health.as_ref().map_or(READINESS_TIMEOUT, |health| {
        READINESS_TIMEOUT.max(health.worst_case() + HEALTH_SLACK)
    })
}

impl Job<'_> {
    pub async fn release(&self, artifact: &DeploymentArtifact) -> AppResult<()> {
        self.ctx.docker.ensure_network().await?;
        let rules = self.deploy_settings().await?;
        let storage = self.storage().await?;
        let recreate = self.replaces_running(&storage).await;
        let environment = self.runtime_environment(artifact).await?;
        let spec = self.workload_spec(&artifact.image_id, environment, storage);
        self.run_pre_deploy(&spec, &rules).await?;
        let previous = self
            .ctx
            .docker
            .application_workloads(&self.application.id.to_string())
            .await?;
        let id = if recreate {
            self.replace(&spec, &previous).await?
        } else {
            self.bring_up(&spec).await?
        };
        self.run_post_deploy(&id, &rules).await;
        if !recreate && previous.iter().any(|container| container.running) {
            self.drain(&rules).await;
        }
        self.retire(&previous).await;
        Ok(())
    }

    async fn replace(
        &self,
        spec: &WorkloadSpec,
        previous: &[WorkloadContainer],
    ) -> AppResult<String> {
        ensure_wanted(self.cancel)?;
        let started = match self.stop_previous(previous).await {
            Ok(()) => self.start_replacement(spec).await,
            Err(error) => Err(error),
        };
        if started.is_err() {
            self.restore(previous).await;
        }
        started
    }

    async fn start_replacement(&self, spec: &WorkloadSpec) -> AppResult<String> {
        ensure_wanted(self.cancel)?;
        self.bring_up(spec).await
    }

    async fn bring_up(&self, spec: &WorkloadSpec) -> AppResult<String> {
        self.log
            .step(&format!("Starting container {}", spec.name))
            .await;
        let id = self.start_and_verify(spec).await?;
        self.switch_or_discard(&id, &spec.name).await?;
        Ok(id)
    }

    fn workload_spec(&self, image: &str, env: Vec<String>, storage: Storage) -> WorkloadSpec {
        let health = storage.health();
        let options = storage.options();
        let limits = storage.workload.limits;
        WorkloadSpec {
            name: self.names.container(),
            image: image.to_owned(),
            application_id: self.application.id.to_string(),
            deployment_id: self.deployment.id.to_string(),
            alias: self.names.alias(),
            env,
            mounts: storage.mounts,
            ports: storage.ports,
            memory_bytes: limits.memory_bytes(),
            nano_cpus: limits.nano_cpus(),
            stop_grace_seconds: storage.workload.stop_grace_seconds,
            health,
            options,
            files: storage.files,
        }
    }

    async fn switch_or_discard(&self, id: &str, name: &str) -> AppResult<()> {
        let switched = self.switch_traffic(name).await;
        if switched.is_err() {
            let _ = self.ctx.docker.remove_workload(id).await;
        }
        switched
    }

    async fn stop_previous(&self, previous: &[WorkloadContainer]) -> AppResult<()> {
        for container in previous.iter().filter(|container| container.running) {
            self.log.step("Stopping previous container").await;
            self.ctx.docker.stop_workload(&container.id).await?;
        }
        Ok(())
    }

    async fn start_and_verify(&self, spec: &WorkloadSpec) -> AppResult<String> {
        let docker = &self.ctx.docker;
        let port = self.probe_port().await;
        let id = docker.run_workload(spec).await?;
        self.log
            .step("Waiting for the container to become ready")
            .await;
        let ready = docker
            .wait_ready(&id, port, readiness_timeout(spec), self.cancel)
            .await;
        if ready.is_err() && !self.cancel.is_cancelled() {
            self.show_container_output(&id).await;
        }
        if ready.is_err() {
            let _ = docker.remove_workload(&id).await;
        }
        ready.map(|()| id)
    }

    async fn show_container_output(&self, id: &str) {
        self.log
            .step("Container did not become ready; last output:")
            .await;
        for line in self.ctx.docker.recent_output(id).await {
            self.log.line(&line).await;
        }
    }

    async fn retire(&self, previous: &[WorkloadContainer]) {
        for container in previous {
            self.log.step("Removing previous container").await;
            if container.running {
                let _ = self.ctx.docker.stop_workload(&container.id).await;
            }
            if let Err(error) = self.ctx.docker.remove_workload(&container.id).await {
                tracing::warn!(code = error.code(), "previous container not removed");
            }
        }
    }

    async fn restore(&self, previous: &[WorkloadContainer]) {
        for container in previous.iter().filter(|container| container.running) {
            self.log.step("Restarting previous container").await;
            if let Err(error) = self.ctx.docker.start_workload(&container.id).await {
                let note = format!("Previous container did not restart: {}", error.code());
                self.log.step(&note).await;
            }
        }
    }
}
