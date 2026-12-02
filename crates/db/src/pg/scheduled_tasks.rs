use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::scheduled_tasks::{DueTask, ScheduledTaskRepo, TaskRecord};

const DUE_BATCH: i64 = 100;

struct TaskRow {
    id: Uuid,
    application_id: Uuid,
    name: String,
    command: String,
    service: Option<String>,
    schedule: String,
    timezone: String,
    timeout_seconds: i32,
    enabled: bool,
    next_run_at: OffsetDateTime,
    organization_id: Uuid,
}

impl From<TaskRow> for DueTask {
    fn from(row: TaskRow) -> Self {
        Self {
            organization_id: row.organization_id.into(),
            task: TaskRecord {
                id: row.id.into(),
                application_id: row.application_id.into(),
                name: row.name,
                command: row.command,
                service: row.service,
                schedule: row.schedule,
                timezone: row.timezone,
                timeout_seconds: row.timeout_seconds.unsigned_abs(),
                enabled: row.enabled,
                next_run_at: row.next_run_at,
            },
        }
    }
}

#[async_trait]
impl ScheduledTaskRepo for PgStore {
    async fn tasks(&self, application_id: Id) -> AppResult<Vec<TaskRecord>> {
        sqlx::query_as!(
            TaskRow,
            "SELECT t.id, t.application_id, t.name, t.command, t.service, t.schedule, t.timezone,
             t.timeout_seconds, t.enabled, t.next_run_at, p.organization_id
             FROM scheduled_tasks t
             JOIN applications a ON a.id = t.application_id
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE t.application_id = $1 ORDER BY t.name",
            application_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| {
            rows.into_iter()
                .map(|row| DueTask::from(row).task)
                .collect()
        })
        .map_err(db_error)
    }

    async fn task(&self, organization_id: Id, id: Id) -> AppResult<Option<TaskRecord>> {
        sqlx::query_as!(
            TaskRow,
            "SELECT t.id, t.application_id, t.name, t.command, t.service, t.schedule, t.timezone,
             t.timeout_seconds, t.enabled, t.next_run_at, p.organization_id
             FROM scheduled_tasks t
             JOIN applications a ON a.id = t.application_id
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE t.id = $1 AND p.organization_id = $2",
            id.as_uuid(),
            organization_id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|row| row.map(|row| DueTask::from(row).task))
        .map_err(db_error)
    }

    async fn save_task(&self, task: TaskRecord) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO scheduled_tasks (id, application_id, name, command, service, schedule,
             timezone, timeout_seconds, enabled, next_run_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (id) DO UPDATE SET name = $3, command = $4, service = $5, schedule = $6,
             timezone = $7, timeout_seconds = $8, enabled = $9, next_run_at = $10",
            task.id.as_uuid(),
            task.application_id.as_uuid(),
            task.name,
            task.command,
            task.service,
            task.schedule,
            task.timezone,
            task.timeout_seconds.cast_signed(),
            task.enabled,
            task.next_run_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn delete_task(&self, id: Id) -> AppResult<()> {
        sqlx::query!("DELETE FROM scheduled_tasks WHERE id = $1", id.as_uuid())
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(db_error)
    }

    async fn due_tasks(&self, now: OffsetDateTime) -> AppResult<Vec<DueTask>> {
        sqlx::query_as!(
            TaskRow,
            "SELECT t.id, t.application_id, t.name, t.command, t.service, t.schedule, t.timezone,
             t.timeout_seconds, t.enabled, t.next_run_at, p.organization_id
             FROM scheduled_tasks t
             JOIN applications a ON a.id = t.application_id
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE t.enabled AND t.next_run_at <= $1
             ORDER BY t.next_run_at LIMIT $2",
            now,
            DUE_BATCH
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn advance_task(
        &self,
        id: Id,
        expected: OffsetDateTime,
        next: OffsetDateTime,
    ) -> AppResult<bool> {
        sqlx::query!(
            "UPDATE scheduled_tasks SET next_run_at = $3 WHERE id = $1 AND next_run_at = $2",
            id.as_uuid(),
            expected,
            next
        )
        .execute(&self.pool)
        .await
        .map(|updated| updated.rows_affected() == 1)
        .map_err(db_error)
    }
}
