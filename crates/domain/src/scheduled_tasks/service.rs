use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::jobs::JobStatus;
use ferrodock_db::scheduled_tasks::{TaskRecord, TaskRunRecord};
use ferrodock_db::{ApplicationRepo, JobQueue, ScheduledTaskRepo, TaskRunRepo};
use ferrodock_infra::deploy_log::DeployLogs;
use serde_json::{Value, json};
use time::OffsetDateTime;

use super::validate;
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::domains::is_compose;
use crate::schedule;
use crate::text::clean_name;

const MAX_TASKS: usize = 50;

pub struct ScheduledTaskParts {
    pub tasks: Arc<dyn ScheduledTaskRepo>,
    pub runs: Arc<dyn TaskRunRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub jobs: Arc<dyn JobQueue>,
    pub logs: DeployLogs,
    pub audit: AuditLog,
}

impl std::fmt::Debug for ScheduledTaskParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScheduledTaskParts")
    }
}

#[derive(Debug, Clone)]
pub struct ScheduledTaskService {
    pub(super) parts: Arc<ScheduledTaskParts>,
}

#[derive(Debug, Clone)]
pub struct TaskInput {
    pub name: String,
    pub command: String,
    pub service: Option<String>,
    pub schedule: String,
    pub timezone: String,
    pub timeout_seconds: u32,
    pub enabled: bool,
}

fn name_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("TASK_EXISTS")
    } else {
        error
    }
}

fn describe(task: &TaskRecord) -> Value {
    json!({
        "application_id": task.application_id,
        "name": task.name,
        "schedule": task.schedule,
        "timezone": task.timezone,
        "enabled": task.enabled,
    })
}

fn build(id: Id, application: &ApplicationRecord, input: &TaskInput) -> AppResult<TaskRecord> {
    let schedule = schedule::normalize(&input.schedule)?;
    let timezone = schedule::timezone(&input.timezone)?;
    Ok(TaskRecord {
        id,
        application_id: application.id,
        name: clean_name(&input.name, "TASK_NAME_INVALID")?,
        command: validate::command(&input.command)?,
        service: validate::service(input.service.as_deref(), is_compose(application))?,
        timeout_seconds: validate::timeout(input.timeout_seconds)?,
        enabled: input.enabled,
        next_run_at: schedule::next_after(&schedule, &timezone, OffsetDateTime::now_utc())?,
        schedule,
        timezone,
    })
}

impl ScheduledTaskService {
    pub fn new(parts: ScheduledTaskParts) -> Self {
        Self {
            parts: Arc::new(parts),
        }
    }

    pub async fn list(
        &self,
        principal: &Principal,
        application_id: Id,
    ) -> AppResult<Vec<(TaskRecord, Option<TaskRunRecord>)>> {
        self.application(principal, application_id).await?;
        let mut latest = self.parts.runs.latest_runs(application_id).await?;
        let tasks = self.parts.tasks.tasks(application_id).await?;
        Ok(tasks
            .into_iter()
            .map(|task| {
                let found = latest.iter().position(|run| run.task_id == task.id);
                let run = found.map(|index| latest.swap_remove(index));
                (task, run)
            })
            .collect())
    }

    pub async fn create(
        &self,
        actor: Actor<'_>,
        application_id: Id,
        input: TaskInput,
    ) -> AppResult<TaskRecord> {
        actor.principal.require(Role::Developer)?;
        let application = self.application(actor.principal, application_id).await?;
        if self.parts.tasks.tasks(application_id).await?.len() >= MAX_TASKS {
            return Err(AppError::validation("TASK_LIMIT").with_param("max", MAX_TASKS));
        }
        let task = build(Id::new(), &application, &input)?;
        self.save(actor, task, "scheduled_task.created").await
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: TaskInput,
    ) -> AppResult<TaskRecord> {
        actor.principal.require(Role::Developer)?;
        let current = self.task(actor.principal, id).await?;
        let application = self
            .application(actor.principal, current.application_id)
            .await?;
        let task = build(id, &application, &input)?;
        self.save(actor, task, "scheduled_task.updated").await
    }

    async fn save(
        &self,
        actor: Actor<'_>,
        task: TaskRecord,
        action: &'static str,
    ) -> AppResult<TaskRecord> {
        self.parts
            .tasks
            .save_task(task.clone())
            .await
            .map_err(name_taken)?;
        self.parts
            .audit
            .change(actor, action, task.id, describe(&task))
            .await;
        Ok(task)
    }

    pub async fn delete(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let task = self.task(actor.principal, id).await?;
        let runs = self.parts.runs.runs(id).await?;
        for run in &runs {
            if matches!(run.status, JobStatus::Queued | JobStatus::Running) {
                self.parts.jobs.request_cancel(run.job_id).await?;
            }
        }
        self.parts.tasks.delete_task(id).await?;
        for run in runs {
            self.parts.logs.remove(run.id).await;
        }
        self.parts
            .audit
            .change(actor, "scheduled_task.deleted", id, describe(&task))
            .await;
        Ok(())
    }

    async fn application(&self, principal: &Principal, id: Id) -> AppResult<ApplicationRecord> {
        self.parts
            .applications
            .find(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }

    pub(super) async fn task(&self, principal: &Principal, id: Id) -> AppResult<TaskRecord> {
        self.parts
            .tasks
            .task(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("TASK_NOT_FOUND"))
    }
}
