use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::jobs::{CancelResult, JobStatus, MAINTENANCE_QUEUE, NewJob};
use ferrodock_db::scheduled_tasks::{
    DueTask, NewTaskRun, SCHEDULED_TASK_JOB, TaskRecord, TaskRunRecord,
};
use ferrodock_infra::deploy_log::LogChunk;
use serde_json::json;
use time::OffsetDateTime;

use super::service::ScheduledTaskService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::schedule;

const KEPT_RUNS: i64 = 50;

fn new_run(organization_id: Id, task: &TaskRecord, manual: bool) -> NewTaskRun {
    let id = Id::new();
    NewTaskRun {
        id,
        task_id: task.id,
        manual,
        skipped: None,
        job: NewJob {
            organization_id: Some(organization_id),
            kind: SCHEDULED_TASK_JOB.to_owned(),
            queue: MAINTENANCE_QUEUE.to_owned(),
            group_key: Some(format!("task:{}", task.id)),
            payload: json!({ "run_id": id }),
        },
    }
}

impl ScheduledTaskService {
    pub async fn runs(&self, principal: &Principal, task_id: Id) -> AppResult<Vec<TaskRunRecord>> {
        self.task(principal, task_id).await?;
        self.parts.runs.runs(task_id).await
    }

    pub async fn log(
        &self,
        principal: &Principal,
        run_id: Id,
        offset: u64,
    ) -> AppResult<(TaskRunRecord, LogChunk)> {
        principal.require(Role::Developer)?;
        let run = self.run(principal, run_id).await?;
        let chunk = self.parts.logs.read(run.id, offset).await?;
        Ok((run, chunk))
    }

    pub async fn run_now(&self, actor: Actor<'_>, task_id: Id) -> AppResult<TaskRunRecord> {
        actor.principal.require(Role::Developer)?;
        let task = self.task(actor.principal, task_id).await?;
        if self.is_active(task_id).await? {
            return Err(AppError::conflict("TASK_STILL_RUNNING"));
        }
        let run = new_run(actor.principal.organization_id, &task, true);
        let run_id = run.id;
        self.record(run).await?;
        let metadata = json!({ "application_id": task.application_id, "name": task.name });
        self.parts
            .audit
            .change(actor, "scheduled_task.started", task_id, metadata)
            .await;
        self.run(actor.principal, run_id).await
    }

    pub async fn cancel(&self, actor: Actor<'_>, run_id: Id) -> AppResult<TaskRunRecord> {
        actor.principal.require(Role::Developer)?;
        let run = self.run(actor.principal, run_id).await?;
        if self.parts.jobs.request_cancel(run.job_id).await? == CancelResult::NotCancellable {
            return Err(AppError::conflict("TASK_NOT_RUNNING"));
        }
        self.parts
            .audit
            .change(actor, "scheduled_task.cancelled", run.task_id, json!({}))
            .await;
        self.run(actor.principal, run_id).await
    }

    pub async fn run_due(&self, now: OffsetDateTime) -> AppResult<usize> {
        let mut queued = 0;
        for due in self.parts.tasks.due_tasks(now).await? {
            match self.start_due(&due, now).await {
                Ok(started) => queued += usize::from(started),
                Err(error) => {
                    tracing::warn!(code = error.code(), task = %due.task.id, "task not queued");
                }
            }
        }
        Ok(queued)
    }

    async fn start_due(&self, due: &DueTask, now: OffsetDateTime) -> AppResult<bool> {
        let task = &due.task;
        let next = schedule::next_after(&task.schedule, &task.timezone, now)?;
        let tasks = &self.parts.tasks;
        if !tasks.advance_task(task.id, task.next_run_at, next).await? {
            return Ok(false);
        }
        let mut run = new_run(due.organization_id, task, false);
        if self.is_active(task.id).await? {
            run.skipped = Some("TASK_STILL_RUNNING");
        }
        let started = run.skipped.is_none();
        self.record(run).await?;
        Ok(started)
    }

    async fn record(&self, run: NewTaskRun) -> AppResult<()> {
        let task_id = run.task_id;
        self.parts.runs.create_run(run).await?;
        for removed in self.parts.runs.prune_runs(task_id, KEPT_RUNS).await? {
            self.parts.logs.remove(removed).await;
        }
        Ok(())
    }

    async fn is_active(&self, task_id: Id) -> AppResult<bool> {
        let runs = self.parts.runs.runs(task_id).await?;
        Ok(runs
            .iter()
            .any(|run| matches!(run.status, JobStatus::Queued | JobStatus::Running)))
    }

    async fn run(&self, principal: &Principal, id: Id) -> AppResult<TaskRunRecord> {
        self.parts
            .runs
            .run(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("TASK_RUN_NOT_FOUND"))
    }
}
