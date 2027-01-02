mod artifact;
mod cleanup;
mod commands;
mod context;
mod environment;
mod image_build;
mod notice;
mod recovery;
mod release;
mod stack;
mod storage;
mod traffic;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::deployments::DeploymentRecord;
use ferrodock_db::jobs::JobRecord;
use ferrodock_domain::previews::PreviewState;
use ferrodock_domain::variables::effective_variables;
use ferrodock_infra::deploy_log::DeployLog;
use ferrodock_infra::docker::MAX_STOP_GRACE_SECONDS;
use ferrodock_infra::realtime::LogSignal;
use tokio_util::sync::CancellationToken;

use self::artifact::Job;
pub use self::context::{DeployContext, Names};
use crate::jobs::{JobHandler, payload_id};

pub use ferrodock_db::deployments::DEPLOYMENT_JOB;

const CANCEL_GRACE: Duration = Duration::from_secs(2 * MAX_STOP_GRACE_SECONDS as u64);

#[derive(Debug, Clone)]
pub struct DeployHandler {
    ctx: Arc<DeployContext>,
}

fn wants_rebuild(job: &JobRecord) -> bool {
    let flag = job.payload.get("rebuild");
    flag.and_then(serde_json::Value::as_bool) == Some(true)
}

impl DeployHandler {
    pub fn new(ctx: DeployContext) -> Self {
        Self { ctx: Arc::new(ctx) }
    }

    async fn subject(
        &self,
        job: &JobRecord,
    ) -> AppResult<(Id, DeploymentRecord, ApplicationRecord)> {
        let not_found = || AppError::not_found("DEPLOYMENT_NOT_FOUND");
        let id = payload_id(job, "deployment_id")?;
        let deployment = self.ctx.deployments.find(id).await?;
        let deployment = deployment.ok_or_else(not_found)?;
        let organization_id = job.organization_id.ok_or_else(not_found)?;
        let application = self
            .ctx
            .applications
            .find(organization_id, deployment.application_id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))?;
        Ok((organization_id, deployment, application))
    }

    async fn deploy(
        &self,
        job: &JobRecord,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let (organization_id, deployment, application) = self.subject(job).await?;
        let ctx = &self.ctx;
        ctx.announce(Some(organization_id), application.id, deployment.id);
        ctx.reporter
            .report(&application, PreviewState::Building)
            .await;
        let host = ctx
            .fleet
            .signed_in_host(organization_id, application.server_id);
        let ctx = &ctx.on(host.await?);
        let names = Names::new(application.id, deployment.id, &application.slug);
        let variables = effective_variables(
            ctx.variables.as_ref(),
            &ctx.secrets,
            organization_id,
            &application,
        )
        .await?;
        let run = Job {
            ctx,
            organization_id,
            application: &application,
            deployment: &deployment,
            names: &names,
            variables: &variables,
            rebuild: wants_rebuild(job),
            log,
            cancel,
        };
        let delivered = run.deliver().await;
        let current = self.record(deployment.id, delivered).await;
        self.clean_up(&ctx.docker, &application, current.as_ref().ok())
            .await;
        current.map(|_| ())
    }
}

fn describe(error: &AppError) -> String {
    let details: Vec<String> = error
        .params()
        .iter()
        .filter(|(key, _)| key.as_str() != "detail")
        .map(|(key, value)| match value {
            serde_json::Value::String(text) => format!("{key} {text}"),
            other => format!("{key} {other}"),
        })
        .collect();
    if details.is_empty() {
        format!("Failed: {}", error.code())
    } else {
        format!("Failed: {} ({})", error.code(), details.join(", "))
    }
}

async fn report_failure(log: &DeployLog, error: &AppError) {
    log.step(&describe(error)).await;
    let detail = error
        .params()
        .get("detail")
        .and_then(serde_json::Value::as_str);
    for line in detail.unwrap_or_default().lines() {
        log.line(line).await;
    }
}

#[async_trait]
impl JobHandler for DeployHandler {
    fn kind(&self) -> &'static str {
        DEPLOYMENT_JOB
    }

    async fn run(&self, job: &JobRecord, cancel: CancellationToken) -> AppResult<()> {
        let id = payload_id(job, "deployment_id")?;
        let signal = LogSignal::new(self.ctx.hub.clone(), job.organization_id, id);
        let log = self.ctx.logs.open(id).await?.with_signal(signal);
        let result = self.deploy(job, &log, &cancel).await;
        match &result {
            Ok(()) => log.step("Deployment finished").await,
            Err(_) if cancel.is_cancelled() => log.step("Deployment cancelled").await,
            Err(error) => report_failure(&log, error).await,
        }
        log.flush().await;
        result
    }

    fn cancel_grace(&self) -> Option<Duration> {
        Some(CANCEL_GRACE)
    }

    async fn recover(&self, job: &JobRecord) -> AppResult<()> {
        self.resume_service(job).await
    }

    async fn finished(&self, job: &JobRecord) {
        let Ok(id) = payload_id(job, "deployment_id") else {
            return;
        };
        if let Ok(Some(deployment)) = self.ctx.deployments.find(id).await {
            self.ctx.announce(
                job.organization_id,
                deployment.application_id,
                deployment.id,
            );
            if let Err(error) = self.notify(job, deployment).await {
                tracing::warn!(code = error.code(), "deployment result not announced");
            }
        }
    }
}
