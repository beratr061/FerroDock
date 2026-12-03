use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;
use uuid::Uuid;

use super::jobs::insert_job;
use super::{PgStore, db_error};
use crate::jobs::JobStatus;
use crate::scheduled_tasks::{NewTaskRun, TaskRunRecord, TaskRunRepo, TaskTarget};

const HISTORY_LIMIT: i64 = 50;

struct RunRow {
    id: Uuid,
    task_id: Uuid,
    job_id: Uuid,
    trigger: String,
    exit_code: Option<i32>,
    status: String,
    error_code: Option<String>,
    created_at: OffsetDateTime,
    started_at: Option<OffsetDateTime>,
    finished_at: Option<OffsetDateTime>,
}

impl From<RunRow> for TaskRunRecord {
    fn from(row: RunRow) -> Self {
        Self {
            id: row.id.into(),
            task_id: row.task_id.into(),
            job_id: row.job_id.into(),
            manual: row.trigger == "manual",
            exit_code: row.exit_code,
            status: JobStatus::parse(&row.status),
            error_code: row.error_code,
            created_at: row.created_at,
            started_at: row.started_at,
            finished_at: row.finished_at,
        }
    }
}

#[async_trait]
impl TaskRunRepo for PgStore {
    async fn create_run(&self, run: NewTaskRun) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let job = insert_job(&mut *tx, run.job).await?;
        if let Some(reason) = run.skipped {
            sqlx::query!(
                "UPDATE jobs SET status = 'cancelled', error_code = $2, finished_at = now()
                 WHERE id = $1",
                job.id.as_uuid(),
                reason
            )
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        sqlx::query!(
            "INSERT INTO scheduled_task_runs (id, task_id, job_id, trigger) VALUES ($1, $2, $3, $4)",
            run.id.as_uuid(),
            run.task_id.as_uuid(),
            job.id.as_uuid(),
            if run.manual { "manual" } else { "schedule" }
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }

    async fn runs(&self, task_id: Id) -> AppResult<Vec<TaskRunRecord>> {
        sqlx::query_as!(
            RunRow,
            "SELECT r.id, r.task_id, r.job_id, r.trigger, r.exit_code, j.status, j.error_code,
             r.created_at, j.started_at, j.finished_at
             FROM scheduled_task_runs r JOIN jobs j ON j.id = r.job_id
             WHERE r.task_id = $1 ORDER BY r.created_at DESC LIMIT $2",
            task_id.as_uuid(),
            HISTORY_LIMIT
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn latest_runs(&self, target: TaskTarget) -> AppResult<Vec<TaskRunRecord>> {
        let target = target.columns();
        sqlx::query_as!(
            RunRow,
            "SELECT DISTINCT ON (r.task_id) r.id, r.task_id, r.job_id, r.trigger, r.exit_code,
             j.status, j.error_code, r.created_at, j.started_at, j.finished_at
             FROM scheduled_task_runs r
             JOIN jobs j ON j.id = r.job_id
             JOIN scheduled_tasks t ON t.id = r.task_id
             WHERE t.application_id IS NOT DISTINCT FROM $1
               AND t.organization_id IS NOT DISTINCT FROM $2
               AND t.server_id IS NOT DISTINCT FROM $3
             ORDER BY r.task_id, r.created_at DESC",
            target.application,
            target.organization,
            target.server
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn run(&self, organization_id: Id, id: Id) -> AppResult<Option<TaskRunRecord>> {
        sqlx::query_as!(
            RunRow,
            "SELECT r.id, r.task_id, r.job_id, r.trigger, r.exit_code, j.status, j.error_code,
             r.created_at, j.started_at, j.finished_at
             FROM scheduled_task_runs r
             JOIN jobs j ON j.id = r.job_id
             JOIN scheduled_tasks t ON t.id = r.task_id
             LEFT JOIN applications a ON a.id = t.application_id
             LEFT JOIN environments e ON e.id = a.environment_id
             LEFT JOIN projects p ON p.id = e.project_id
             WHERE r.id = $1 AND COALESCE(t.organization_id, p.organization_id) = $2",
            id.as_uuid(),
            organization_id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|row| row.map(Into::into))
        .map_err(db_error)
    }

    async fn record_exit(&self, id: Id, exit_code: i64) -> AppResult<()> {
        sqlx::query!(
            "UPDATE scheduled_task_runs SET exit_code = $2 WHERE id = $1",
            id.as_uuid(),
            i32::try_from(exit_code).ok()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn prune_runs(&self, task_id: Id, keep: i64) -> AppResult<Vec<Id>> {
        let removed = sqlx::query!(
            "SELECT r.id, r.job_id FROM scheduled_task_runs r JOIN jobs j ON j.id = r.job_id
             WHERE r.task_id = $1 AND j.status NOT IN ('queued', 'running')
             ORDER BY r.created_at DESC OFFSET $2",
            task_id.as_uuid(),
            keep
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let jobs: Vec<Uuid> = removed.iter().map(|row| row.job_id).collect();
        sqlx::query!("DELETE FROM jobs WHERE id = ANY ($1)", &jobs)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        Ok(removed.into_iter().map(|row| row.id.into()).collect())
    }
}
