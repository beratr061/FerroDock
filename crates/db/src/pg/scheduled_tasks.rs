use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::scheduled_tasks::{DueTask, ScheduledTaskRepo, TaskRecord, TaskTarget};

const DUE_BATCH: i64 = 100;

struct TaskRow {
    id: Uuid,
    application_id: Option<Uuid>,
    server_id: Option<Uuid>,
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

#[derive(Default)]
struct Wanted {
    id: Option<Id>,
    target: Option<TaskTarget>,
    due: Option<OffsetDateTime>,
}

impl From<TaskRow> for DueTask {
    fn from(row: TaskRow) -> Self {
        let organization_id = row.organization_id.into();
        let target = match row.application_id {
            Some(id) => TaskTarget::Application(id.into()),
            None => TaskTarget::Host {
                organization_id,
                server_id: row.server_id.map(Into::into),
            },
        };
        Self {
            organization_id,
            task: TaskRecord {
                id: row.id.into(),
                target,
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

impl PgStore {
    async fn matching_tasks(&self, wanted: Wanted) -> AppResult<Vec<DueTask>> {
        let target = wanted.target.map(TaskTarget::columns).unwrap_or_default();
        sqlx::query_as!(
            TaskRow,
            "SELECT t.id, t.application_id, t.server_id, t.name, t.command, t.service, t.schedule,
             t.timezone, t.timeout_seconds, t.enabled, t.next_run_at,
             COALESCE(t.organization_id, p.organization_id) AS \"organization_id!\"
             FROM scheduled_tasks t
             LEFT JOIN applications a ON a.id = t.application_id
             LEFT JOIN environments e ON e.id = a.environment_id
             LEFT JOIN projects p ON p.id = e.project_id
             WHERE ($1::uuid IS NULL OR t.id = $1)
               AND (NOT $2 OR (t.application_id IS NOT DISTINCT FROM $3
                    AND t.organization_id IS NOT DISTINCT FROM $4
                    AND t.server_id IS NOT DISTINCT FROM $5))
               AND ($6::timestamptz IS NULL OR (t.enabled AND t.next_run_at <= $6))
             ORDER BY CASE WHEN $6 IS NULL THEN NULL ELSE t.next_run_at END, t.name LIMIT $7",
            wanted.id.map(|id| id.as_uuid()),
            wanted.target.is_some(),
            target.application,
            target.organization,
            target.server,
            wanted.due,
            DUE_BATCH
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }
}

#[async_trait]
impl ScheduledTaskRepo for PgStore {
    async fn tasks(&self, target: TaskTarget) -> AppResult<Vec<TaskRecord>> {
        let found = self
            .matching_tasks(Wanted {
                target: Some(target),
                ..Wanted::default()
            })
            .await?;
        Ok(found.into_iter().map(|found| found.task).collect())
    }

    async fn task(&self, organization_id: Id, id: Id) -> AppResult<Option<TaskRecord>> {
        let found = self
            .matching_tasks(Wanted {
                id: Some(id),
                ..Wanted::default()
            })
            .await?;
        Ok(found
            .into_iter()
            .find(|found| found.organization_id == organization_id)
            .map(|found| found.task))
    }

    async fn save_task(&self, task: TaskRecord) -> AppResult<()> {
        let target = task.target.columns();
        sqlx::query!(
            "INSERT INTO scheduled_tasks (id, application_id, organization_id, server_id, name,
             command, service, schedule, timezone, timeout_seconds, enabled, next_run_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             ON CONFLICT (id) DO UPDATE SET name = $5, command = $6, service = $7, schedule = $8,
             timezone = $9, timeout_seconds = $10, enabled = $11, next_run_at = $12",
            task.id.as_uuid(),
            target.application,
            target.organization,
            target.server,
            task.name,
            task.command,
            task.service,
            task.schedule,
            task.timezone,
            i32::try_from(task.timeout_seconds).map_err(AppError::internal)?,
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
        self.matching_tasks(Wanted {
            due: Some(now),
            ..Wanted::default()
        })
        .await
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
