use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::jobs::{JobRecord, JobStatus};
use ferrodock_db::scheduled_tasks::{SCHEDULED_TASK_JOB, TaskRecord, TaskRunRecord};
use ferrodock_db::{ApplicationRepo, ScheduledTaskRepo, TaskRunRepo};
use ferrodock_infra::deploy_log::{DeployLog, DeployLogs};
use ferrodock_infra::docker::{AttendedCommand, AttendedEnd, DockerEngine, compose_project};
use tokio_util::sync::CancellationToken;

use crate::jobs::{JobHandler, payload_id};

#[derive(Clone)]
pub struct TaskContext {
    pub docker: DockerEngine,
    pub tasks: Arc<dyn ScheduledTaskRepo>,
    pub runs: Arc<dyn TaskRunRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub logs: DeployLogs,
    pub events: Arc<dyn EventBus>,
}

impl std::fmt::Debug for TaskContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TaskContext")
    }
}

#[derive(Debug)]
pub struct TaskHandler {
    ctx: TaskContext,
}

impl TaskHandler {
    pub fn new(ctx: TaskContext) -> Self {
        Self { ctx }
    }

    async fn load(&self, job: &JobRecord) -> AppResult<(TaskRecord, TaskRunRecord)> {
        let not_found = || AppError::not_found("TASK_NOT_FOUND");
        let organization_id = job.organization_id.ok_or_else(not_found)?;
        let run = self
            .ctx
            .runs
            .run(organization_id, payload_id(job, "run_id")?)
            .await?
            .ok_or_else(not_found)?;
        let task = self
            .ctx
            .tasks
            .task(organization_id, run.task_id)
            .await?
            .ok_or_else(not_found)?;
        Ok((task, run))
    }

    async fn container(&self, task: &TaskRecord) -> AppResult<String> {
        let docker = &self.ctx.docker;
        let found = if let Some(service) = &task.service {
            let project = compose_project(task.application_id);
            docker.compose_service_container(&project, service).await?
        } else {
            let owner = task.application_id.to_string();
            let containers = docker.application_workloads(&owner).await?;
            containers
                .into_iter()
                .find(|container| container.running)
                .map(|container| container.id)
        };
        found.ok_or_else(|| AppError::conflict("TASK_CONTAINER_NOT_RUNNING"))
    }

    async fn execute(
        &self,
        (task, run_id): (&TaskRecord, Id),
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let container = self.container(task).await?;
        let command = AttendedCommand {
            container: &container,
            script: &task.command,
            run_id,
            timeout: Duration::from_secs(u64::from(task.timeout_seconds)),
        };
        match self.ctx.docker.run_attended(command, log, cancel).await? {
            AttendedEnd::TimedOut => Err(AppError::validation("TASK_TIMED_OUT")),
            AttendedEnd::Exited(code) => {
                self.ctx.runs.record_exit(run_id, code).await?;
                if code == 0 {
                    return Ok(());
                }
                Err(AppError::validation("TASK_FAILED").with_param("exit_code", code))
            }
        }
    }

    async fn announce(&self, job: &JobRecord) -> AppResult<()> {
        let (task, run) = self.load(job).await?;
        let kind = match run.status {
            JobStatus::Succeeded => NoticeKind::TaskSucceeded,
            JobStatus::Failed => NoticeKind::TaskFailed,
            _ => return Ok(()),
        };
        let Some(organization_id) = job.organization_id else {
            return Ok(());
        };
        let application = self
            .ctx
            .applications
            .find(organization_id, task.application_id)
            .await?;
        let owner = application.map_or_else(String::new, |found| format!("{}: ", found.name));
        let mut notice = Notice::new(kind, Some(organization_id), format!("{owner}{}", task.name))
            .error(run.error_code)
            .link(format!("/applications/{}?tab=tasks", task.application_id));
        if let Some(code) = run.exit_code.filter(|code| *code != 0) {
            notice = notice.detail(NoticeField::ExitCode, code.to_string());
        }
        self.ctx.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }
}

#[async_trait]
impl JobHandler for TaskHandler {
    fn kind(&self) -> &'static str {
        SCHEDULED_TASK_JOB
    }

    fn repeats_after_restart(&self) -> bool {
        false
    }

    async fn run(&self, job: &JobRecord, cancel: CancellationToken) -> AppResult<()> {
        let (task, run) = self.load(job).await?;
        let log = self.ctx.logs.open(run.id).await?;
        let result = self.execute((&task, run.id), &log, &cancel).await;
        match &result {
            Ok(()) => log.step("Task finished").await,
            Err(_) if cancel.is_cancelled() => log.step("Task stopped").await,
            Err(error) => log.step(&format!("Failed: {}", error.code())).await,
        }
        log.flush().await;
        result
    }

    async fn finished(&self, job: &JobRecord) {
        if let Err(error) = self.announce(job).await {
            tracing::warn!(code = error.code(), "task result not announced");
        }
    }
}
