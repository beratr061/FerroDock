use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;

use super::db_error;
use crate::records::OrganizationRecord;

pub(super) async fn project_of(pool: &PgPool, resource_id: Id) -> AppResult<Option<Id>> {
    sqlx::query_scalar!(
        r#"WITH workloads AS (
             SELECT id, environment_id FROM applications
             UNION ALL SELECT id, environment_id FROM databases
         ), owned AS (
             SELECT id, id AS workload_id FROM workloads
             UNION ALL SELECT id, application_id FROM deployments
             UNION ALL SELECT id, COALESCE(database_id, application_id) FROM backup_runs
             UNION ALL SELECT id, application_id FROM scheduled_tasks
             UNION ALL SELECT r.id, t.application_id FROM scheduled_task_runs r
                 JOIN scheduled_tasks t ON t.id = r.task_id
         )
         SELECT id AS "project_id!" FROM projects WHERE id = $1
         UNION ALL SELECT project_id FROM environments WHERE id = $1
         UNION ALL SELECT e.project_id FROM owned o
             JOIN workloads w ON w.id = o.workload_id
             JOIN environments e ON e.id = w.environment_id
             WHERE o.id = $1"#,
        resource_id.as_uuid()
    )
    .fetch_optional(pool)
    .await
    .map(|id| id.map(Id::from))
    .map_err(db_error)
}

pub(super) async fn owns_panel(pool: &PgPool, id: Id) -> AppResult<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM organizations WHERE id = $1 AND owns_panel) AS "owns!""#,
        id.as_uuid()
    )
    .fetch_one(pool)
    .await
    .map_err(db_error)
}

pub(super) async fn create(
    pool: &PgPool,
    organization: OrganizationRecord,
    owner_id: Id,
) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO organizations (id, name, slug) VALUES ($1, $2, $3)",
        organization.id.as_uuid(),
        organization.name,
        organization.slug
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO org_members (organization_id, user_id, role) VALUES ($1, $2, 'owner')",
        organization.id.as_uuid(),
        owner_id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    tx.commit().await.map_err(db_error)
}

pub(super) async fn rename(pool: &PgPool, id: Id, name: &str) -> AppResult<()> {
    sqlx::query!(
        "UPDATE organizations SET name = $2 WHERE id = $1",
        id.as_uuid(),
        name
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn delete_empty(pool: &PgPool, id: Id) -> AppResult<bool> {
    sqlx::query!(
        "DELETE FROM organizations o WHERE o.id = $1 AND NOT o.owns_panel
         AND NOT EXISTS (SELECT 1 FROM projects p WHERE p.organization_id = o.id)
         AND NOT EXISTS (SELECT 1 FROM servers s WHERE s.organization_id = o.id)
         AND NOT EXISTS (SELECT 1 FROM backup_destinations d WHERE d.organization_id = o.id)",
        id.as_uuid()
    )
    .execute(pool)
    .await
    .map(|result| result.rows_affected() > 0)
    .map_err(db_error)
}
