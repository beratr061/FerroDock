use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::jobs::JobStatus;
use ferrodock_db::scheduled_tasks::{TaskRecord, TaskRunRecord, TaskTarget};
use ferrodock_db::{ApplicationRepo, JobQueue, ScheduledTaskRepo, TaskRunRepo};
use ferrodock_infra::deploy_log::DeployLogs;
use serde_json::{Value, json};
use time::OffsetDateTime;

use super::validate;
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::domains::is_compose;
use crate::schedule;
use crate::servers::Fleet;
use crate::text::clean_name;

const MAX_TASKS: usize = 50;

pub struct ScheduledTaskParts {
    pub tasks: Arc<dyn ScheduledTaskRepo>,
    pub runs: Arc<dyn TaskRunRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub fleet: Fleet,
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

pub(super) fn role_for(target: TaskTarget) -> Role {
    match target {
        TaskTarget::Application(_) => Role::Developer,
        TaskTarget::Host { .. } => Role::Owner,
    }
}

pub(super) fn describe(task: &TaskRecord) -> Value {
    let (application_id, server_id) = match task.target {
        TaskTarget::Application(id) => (Some(id), None),
        TaskTarget::Host { server_id, .. } => (None, server_id),
    };
    json!({
        "application_id": application_id,
        "server_id": server_id,
        "name": task.name,
        "schedule": task.schedule,
        "timezone": task.timezone,
        "enabled": task.enabled,
    })
}

fn build(id: Id, target: TaskTarget, compose: bool, input: &TaskInput) -> AppResult<TaskRecord> {
    let schedule = schedule::normalize(&input.schedule)?;
    let timezone = schedule::timezone(&input.timezone)?;
    Ok(TaskRecord {
        id,
        target,
        name: clean_name(&input.name, "TASK_NAME_INVALID")?,
        command: validate::command(&input.command)?,
        service: validate::service(input.service.as_deref(), compose)?,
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
        target: TaskTarget,
    ) -> AppResult<Vec<(TaskRecord, Option<TaskRunRecord>)>> {
        match target {
            TaskTarget::Application(id) => self.application(principal, id).await.map(|_| ())?,
            TaskTarget::Host { .. } => principal.require(Role::Owner)?,
        }
        let mut latest = self.parts.runs.latest_runs(target).await?;
        let tasks = self.parts.tasks.tasks(target).await?;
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
        target: TaskTarget,
        input: TaskInput,
    ) -> AppResult<TaskRecord> {
        let compose = self.prepare_target(actor.principal, target).await?;
        if self.parts.tasks.tasks(target).await?.len() >= MAX_TASKS {
            return Err(AppError::validation("TASK_LIMIT").with_param("max", MAX_TASKS));
        }
        let task = build(Id::new(), target, compose, &input)?;
        self.save(actor, task, "scheduled_task.created").await
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: TaskInput,
    ) -> AppResult<TaskRecord> {
        let target = self.task(actor.principal, id).await?.target;
        let compose = self.prepare_target(actor.principal, target).await?;
        let task = build(id, target, compose, &input)?;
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
        let task = self.managed_task(actor.principal, id).await?;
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

    async fn prepare_target(&self, principal: &Principal, target: TaskTarget) -> AppResult<bool> {
        principal.require(role_for(target))?;
        match target {
            TaskTarget::Application(id) => self
                .application(principal, id)
                .await
                .map(|application| is_compose(&application)),
            TaskTarget::Host { server_id, .. } => {
                let organization_id = principal.organization_id;
                let access = self.parts.fleet.shell_access(organization_id, server_id);
                access.await.map(|_| false)
            }
        }
    }

    pub(super) async fn managed_task(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<TaskRecord> {
        let task = self.task(principal, id).await?;
        principal.require(role_for(task.target))?;
        Ok(task)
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
            .filter(|task| {
                matches!(task.target, TaskTarget::Application(_)) || principal.role == Role::Owner
            })
            .ok_or_else(|| AppError::not_found("TASK_NOT_FOUND"))
    }
}
