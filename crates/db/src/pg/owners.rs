use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};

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
}
