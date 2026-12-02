use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::owners::{WorkloadOwner, WorkloadOwnerRepo};

#[async_trait]
impl WorkloadOwnerRepo for PgStore {
    async fn workload_owner(&self, id: Id) -> AppResult<Option<WorkloadOwner>> {
        sqlx::query!(
            "SELECT w.name AS \"name!\", w.is_database AS \"is_database!\", p.organization_id
             FROM (
                 SELECT id, environment_id, name, false AS is_database FROM applications
                 UNION ALL
                 SELECT id, environment_id, name, true FROM databases
             ) w
             JOIN environments e ON e.id = w.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE w.id = $1",
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|row| {
            row.map(|row| WorkloadOwner {
                id,
                organization_id: row.organization_id.into(),
                name: row.name,
                is_database: row.is_database,
            })
        })
        .map_err(db_error)
    }

    async fn runs_without_owner(&self, ids: &[Id]) -> AppResult<Vec<Id>> {
        let ids: Vec<Uuid> = ids.iter().map(Id::as_uuid).collect();
        sqlx::query_scalar!(
            "SELECT run.id AS \"id!\" FROM UNNEST($1::uuid[]) AS run (id)
             WHERE NOT EXISTS (SELECT 1 FROM deployments d WHERE d.id = run.id)
               AND NOT EXISTS (SELECT 1 FROM scheduled_task_runs r WHERE r.id = run.id)",
            &ids
        )
        .fetch_all(&self.pool)
        .await
        .map(|found| found.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }
}
