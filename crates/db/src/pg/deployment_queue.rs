use ferrodock_core::{AppResult, Id};
use sqlx::{Postgres, Transaction};

use super::db_error;
use super::jobs::insert_job;
use crate::deployments::{NewDeployment, SUPERSEDED};

pub(super) async fn supersede_queued(
    tx: &mut Transaction<'_, Postgres>,
    application_id: Id,
) -> AppResult<bool> {
    sqlx::query!(
        "SELECT id FROM applications WHERE id = $1 FOR UPDATE",
        application_id.as_uuid()
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let replaced = sqlx::query_scalar!(
        "UPDATE jobs j SET status = 'cancelled', error_code = $2, finished_at = now()
         FROM deployments d
         WHERE d.job_id = j.id AND d.application_id = $1 AND d.kind = 'deploy'
           AND j.status = 'queued'
         RETURNING COALESCE((j.payload ->> 'rebuild')::boolean, false) AS \"rebuild!\"",
        application_id.as_uuid(),
        SUPERSEDED
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(replaced.into_iter().any(|rebuild| rebuild))
}

pub(super) async fn insert_deployment(
    tx: &mut Transaction<'_, Postgres>,
    deployment: NewDeployment,
) -> AppResult<Id> {
    let job = insert_job(&mut **tx, deployment.job).await?;
    sqlx::query!(
        "INSERT INTO deployments
         (id, application_id, job_id, kind, rollback_of, created_by, commit_sha, git_tag)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        deployment.id.as_uuid(),
        deployment.application_id.as_uuid(),
        job.id.as_uuid(),
        deployment.kind.as_str(),
        deployment.rollback_of.map(|id| id.as_uuid()),
        deployment.created_by.map(|id| id.as_uuid()),
        deployment.commit_sha,
        deployment.git_tag
    )
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(job.id)
}
