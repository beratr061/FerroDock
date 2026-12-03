use ferrodock_domain::scheduled_tasks::{TaskInput, TaskRecord, TaskRunRecord, TaskTarget};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::deployments::DeploymentStatusDto;

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScheduledTaskRequest {
    pub name: String,
    pub command: String,
    pub service: Option<String>,
    pub schedule: String,
    pub timezone: String,
    pub timeout_seconds: u32,
    pub enabled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskRunDto {
    pub id: Uuid,
    pub task_id: Uuid,
    pub manual: bool,
    pub status: DeploymentStatusDto,
    pub error_code: Option<String>,
    pub exit_code: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub finished_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ScheduledTaskDto {
    pub id: Uuid,
    pub application_id: Option<Uuid>,
    pub server_id: Option<Uuid>,
    pub name: String,
    pub command: String,
    pub service: Option<String>,
    pub schedule: String,
    pub timezone: String,
    pub timeout_seconds: u32,
    pub enabled: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub next_run_at: OffsetDateTime,
    pub last_run: Option<TaskRunDto>,
}

impl From<ScheduledTaskRequest> for TaskInput {
    fn from(request: ScheduledTaskRequest) -> Self {
        Self {
            name: request.name,
            command: request.command,
            service: request.service,
            schedule: request.schedule,
            timezone: request.timezone,
            timeout_seconds: request.timeout_seconds,
            enabled: request.enabled,
        }
    }
}

impl From<TaskRunRecord> for TaskRunDto {
    fn from(run: TaskRunRecord) -> Self {
        Self {
            id: run.id.as_uuid(),
            task_id: run.task_id.as_uuid(),
            manual: run.manual,
            status: run.status.into(),
            error_code: run.error_code,
            exit_code: run.exit_code,
            created_at: run.created_at,
            started_at: run.started_at,
            finished_at: run.finished_at,
        }
    }
}

impl ScheduledTaskDto {
    pub fn new(task: TaskRecord, last_run: Option<TaskRunRecord>) -> Self {
        let (application_id, server_id) = match task.target {
            TaskTarget::Application(id) => (Some(id.as_uuid()), None),
            TaskTarget::Host { server_id, .. } => (None, server_id.map(|id| id.as_uuid())),
        };
        Self {
            id: task.id.as_uuid(),
            application_id,
            server_id,
            name: task.name,
            command: task.command,
            service: task.service,
            schedule: task.schedule,
            timezone: task.timezone,
            timeout_seconds: task.timeout_seconds,
            enabled: task.enabled,
            next_run_at: task.next_run_at,
            last_run: last_run.map(Into::into),
        }
    }
}
