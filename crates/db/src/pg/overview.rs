use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use sqlx::types::Json;
use uuid::Uuid;

use super::overview_rows::{ApplicationOverviewRow, RecentRow};
use super::{PgStore, db_error};
use crate::overview::{
    ApplicationOverview, DatabaseOverview, OverviewRepo, RecentDeployment, ServiceOverview,
};

#[async_trait]
impl OverviewRepo for PgStore {
    async fn applications(&self, organization_id: Id) -> AppResult<Vec<ApplicationOverview>> {
        sqlx::query_as!(
            ApplicationOverviewRow,
            "SELECT a.id, e.project_id, a.environment_id, a.server_id, a.name, a.source_kind,
             COALESCE(a.image, a.git_url, '') AS \"location!\",
             (SELECT COALESCE(jsonb_agg(t.name ORDER BY t.name), '[]'::jsonb)
                FROM application_tags t WHERE t.application_id = a.id)
                AS \"tags!: Json<Vec<String>>\",
             (SELECT (CASE WHEN o.https THEN 'https://' ELSE 'http://' END) || o.host
                || (CASE WHEN o.path_prefix = '/' THEN '' ELSE o.path_prefix END)
                FROM domains o WHERE o.application_id = a.id AND o.enabled
                ORDER BY o.created_at, o.id LIMIT 1) AS address,
             last.status AS \"last_status?\", last.created_at AS \"last_deployed_at?\"
             FROM applications a
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             LEFT JOIN LATERAL (
                SELECT j.status, d.created_at FROM deployments d JOIN jobs j ON j.id = d.job_id
                WHERE d.application_id = a.id AND j.status <> 'cancelled'
                ORDER BY d.created_at DESC, d.id DESC LIMIT 1
             ) last ON true
             WHERE p.organization_id = $1 AND a.preview_of IS NULL
             ORDER BY lower(a.name), a.id",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(ApplicationOverview::from).collect())
        .map_err(db_error)
    }

    async fn databases(&self, organization_id: Id) -> AppResult<Vec<DatabaseOverview>> {
        let rows = sqlx::query!(
            "SELECT d.id, e.project_id, d.environment_id, d.server_id, d.name, d.engine,
             d.version, d.status
             FROM databases d
             JOIN environments e ON e.id = d.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1
             ORDER BY lower(d.name), d.id",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| DatabaseOverview {
                service: ServiceOverview {
                    id: row.id.into(),
                    project_id: row.project_id.into(),
                    environment_id: row.environment_id.into(),
                    server_id: row.server_id.map(Id::from),
                    name: row.name,
                },
                engine: row.engine,
                version: row.version,
                status: row.status,
            })
            .collect())
    }

    async fn recent_deployments(
        &self,
        organization_id: Id,
        projects: Option<&[Id]>,
        limit: i64,
    ) -> AppResult<Vec<RecentDeployment>> {
        let projects: Option<Vec<Uuid>> = projects.map(|ids| ids.iter().map(Id::as_uuid).collect());
        sqlx::query_as!(
            RecentRow,
            "SELECT d.id, d.application_id, d.job_id, d.kind, d.rollback_of, d.commit_sha,
             d.git_tag, d.image_ref, d.image_id, d.created_by, d.created_at, j.status, j.error_code,
             j.started_at, j.finished_at, a.name AS application_name, p.id AS project_id,
             p.name AS project_name, e.name AS environment_name
             FROM deployments d
             JOIN jobs j ON j.id = d.job_id
             JOIN applications a ON a.id = d.application_id
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1 AND a.preview_of IS NULL
               AND ($2::uuid[] IS NULL OR p.id = ANY($2))
             ORDER BY d.created_at DESC, d.id DESC LIMIT $3",
            organization_id.as_uuid(),
            projects.as_deref(),
            limit
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(RecentDeployment::from).collect())
        .map_err(db_error)
    }
}
