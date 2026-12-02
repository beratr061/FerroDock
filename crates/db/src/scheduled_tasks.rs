use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::jobs::{JobStatus, NewJob};

pub const SCHEDULED_TASK_JOB: &str = "application.task";

#[derive(Debug, Clone)]
pub struct TaskRecord {
    pub id: Id,
    pub application_id: Id,
    pub name: String,
    pub command: String,
    pub service: Option<String>,
    pub schedule: String,
    pub timezone: String,
    pub timeout_seconds: u32,
    pub enabled: bool,
    pub next_run_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct DueTask {
    pub task: TaskRecord,
    pub organization_id: Id,
}

#[derive(Debug, Clone)]
pub struct NewTaskRun {
    pub id: Id,
    pub task_id: Id,
    pub manual: bool,
    pub skipped: Option<&'static str>,
    pub job: NewJob,
}

#[derive(Debug, Clone)]
pub struct TaskRunRecord {
    pub id: Id,
    pub task_id: Id,
    pub job_id: Id,
    pub manual: bool,
    pub exit_code: Option<i32>,
    pub status: JobStatus,
    pub error_code: Option<String>,
    pub created_at: OffsetDateTime,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
}

#[async_trait]
pub trait ScheduledTaskRepo: Send + Sync + 'static {
    async fn tasks(&self, application_id: Id) -> AppResult<Vec<TaskRecord>>;
    async fn task(&self, organization_id: Id, id: Id) -> AppResult<Option<TaskRecord>>;
    async fn save_task(&self, task: TaskRecord) -> AppResult<()>;
    async fn delete_task(&self, id: Id) -> AppResult<()>;
    async fn due_tasks(&self, now: OffsetDateTime) -> AppResult<Vec<DueTask>>;
    async fn advance_task(
        &self,
        id: Id,
        expected: OffsetDateTime,
        next: OffsetDateTime,
    ) -> AppResult<bool>;
}

#[async_trait]
pub trait TaskRunRepo: Send + Sync + 'static {
    async fn create_run(&self, run: NewTaskRun) -> AppResult<()>;
    async fn runs(&self, task_id: Id) -> AppResult<Vec<TaskRunRecord>>;
    async fn latest_runs(&self, application_id: Id) -> AppResult<Vec<TaskRunRecord>>;
    async fn run(&self, organization_id: Id, id: Id) -> AppResult<Option<TaskRunRecord>>;
    async fn record_exit(&self, id: Id, exit_code: i64) -> AppResult<()>;
    async fn prune_runs(&self, task_id: Id, keep: i64) -> AppResult<Vec<Id>>;
}
