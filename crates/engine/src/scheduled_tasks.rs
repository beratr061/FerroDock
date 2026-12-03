use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::jobs::{JobRecord, JobStatus};
use ferrodock_db::scheduled_tasks::{SCHEDULED_TASK_JOB, TaskRecord, TaskRunRecord, TaskTarget};
use ferrodock_db::{ApplicationRepo, ScheduledTaskRepo, TaskRunRepo};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::deploy_log::{DeployLog, DeployLogs};
use ferrodock_infra::docker::{AttendedCommand, AttendedEnd, DockerEngine, compose_project};
use tokio_util::sync::CancellationToken;

use crate::jobs::{JobHandler, payload_id};

#[derive(Clone)]
pub struct TaskContext {
    pub fleet: Fleet,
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

    async fn load(&self, job: &JobRecord) -> AppResult<(Id, TaskRecord, TaskRunRecord)> {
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
        Ok((organization_id, task, run))
    }

    async fn container(
        docker: &DockerEngine,
        application_id: Id,
        task: &TaskRecord,
    ) -> AppResult<String> {
        let found = if let Some(service) = &task.service {
            let project = compose_project(application_id);
            docker.compose_service_container(&project, service).await?
        } else {
            let owner = application_id.to_string();
            let containers = docker.application_workloads(&owner).await?;
            containers
                .into_iter()
                .find(|container| container.running)
                .map(|container| container.id)
        };
        found.ok_or_else(|| AppError::conflict("TASK_CONTAINER_NOT_RUNNING"))
    }

    async fn attend(
        &self,
        (organization_id, task, run_id): (Id, &TaskRecord, Id),
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<AttendedEnd> {
        let timeout = Duration::from_secs(u64::from(task.timeout_seconds));
        let command = AttendedCommand {
            container: "",
            script: &task.command,
            run_id,
            timeout,
        };
        match task.target {
            TaskTarget::Application(id) => {
                let applications = &self.ctx.applications;
                let application = applications
                    .find(organization_id, id)
                    .await?
                    .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))?;
                let host = self.ctx.fleet.host(application.server_id).await?;
                let container = Self::container(&host.docker, id, task).await?;
                let command = AttendedCommand {
                    container: &container,
                    ..command
                };
                host.docker.run_attended(command, log, cancel).await
            }
            TaskTarget::Host { server_id, .. } => {
                let fleet = &self.ctx.fleet;
                if let Some(ssh) = fleet.shell_access(organization_id, server_id).await? {
                    let script = (run_id, task.command.as_str());
                    ssh.run_attended(script, timeout, log, cancel).await
                } else {
                    let docker = &fleet.panel().docker;
                    docker.run_attended_on_host(command, log, cancel).await
                }
            }
        }
    }

    async fn execute(
        &self,
        (organization_id, task, run_id): (Id, &TaskRecord, Id),
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        match self
            .attend((organization_id, task, run_id), log, cancel)
            .await?
        {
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

    async fn owner(
        &self,
        organization_id: Id,
        task: &TaskRecord,
    ) -> AppResult<(Option<String>, String)> {
        match task.target {
            TaskTarget::Application(id) => {
                let application = self.ctx.applications.find(organization_id, id).await?;
                let name = application.map(|found| found.name);
                Ok((name, format!("/applications/{id}")))
            }
            TaskTarget::Host { server_id, .. } => {
                let page = server_id.map_or_else(|| "panel".to_owned(), |id| id.to_string());
                Ok((
                    self.ctx.fleet.name(server_id).await,
                    format!("/servers/{page}"),
                ))
            }
        }
    }

    async fn announce(&self, job: &JobRecord) -> AppResult<()> {
        let (organization_id, task, run) = self.load(job).await?;
        let kind = match run.status {
            JobStatus::Succeeded => NoticeKind::TaskSucceeded,
            JobStatus::Failed => NoticeKind::TaskFailed,
            _ => return Ok(()),
        };
        let (owner, page) = self.owner(organization_id, &task).await?;
        let owner = owner.map_or_else(String::new, |name| format!("{name}: "));
        let mut notice = Notice::new(kind, Some(organization_id), format!("{owner}{}", task.name))
            .error(run.error_code)
            .link(format!("{page}?tab=tasks"));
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
        let (organization_id, task, run) = self.load(job).await?;
        let log = self.ctx.logs.open(run.id).await?;
        let result = self
            .execute((organization_id, &task, run.id), &log, &cancel)
            .await;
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
