use ferrodock_core::Id;
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::deployments::{DeploymentKind, DeploymentRecord};
use crate::jobs::JobStatus;
use crate::overview::{ApplicationOverview, RecentDeployment, ServiceOverview};

pub(super) struct ApplicationOverviewRow {
    pub(super) id: Uuid,
    pub(super) project_id: Uuid,
    pub(super) environment_id: Uuid,
    pub(super) server_id: Option<Uuid>,
    pub(super) name: String,
    pub(super) source_kind: String,
    pub(super) location: String,
    pub(super) tags: Json<Vec<String>>,
    pub(super) address: Option<String>,
    pub(super) last_status: Option<String>,
    pub(super) last_deployed_at: Option<OffsetDateTime>,
}

impl From<ApplicationOverviewRow> for ApplicationOverview {
    fn from(row: ApplicationOverviewRow) -> Self {
        Self {
            service: ServiceOverview {
                id: row.id.into(),
                project_id: row.project_id.into(),
                environment_id: row.environment_id.into(),
                server_id: row.server_id.map(Id::from),
                name: row.name,
            },
            source_kind: row.source_kind,
            location: row.location,
            tags: row.tags.0,
            address: row.address,
            last_status: row.last_status.as_deref().map(JobStatus::parse),
            last_deployed_at: row.last_deployed_at,
        }
    }
}

pub(super) struct RecentRow {
    pub(super) id: Uuid,
    pub(super) application_id: Uuid,
    pub(super) job_id: Uuid,
    pub(super) kind: String,
    pub(super) rollback_of: Option<Uuid>,
    pub(super) commit_sha: Option<String>,
    pub(super) git_tag: Option<String>,
    pub(super) image_ref: Option<String>,
    pub(super) image_id: Option<String>,
    pub(super) created_by: Option<Uuid>,
    pub(super) created_at: OffsetDateTime,
    pub(super) status: String,
    pub(super) error_code: Option<String>,
    pub(super) started_at: Option<OffsetDateTime>,
    pub(super) finished_at: Option<OffsetDateTime>,
    pub(super) application_name: String,
    pub(super) project_id: Uuid,
    pub(super) project_name: String,
    pub(super) environment_name: String,
}

impl From<RecentRow> for RecentDeployment {
    fn from(row: RecentRow) -> Self {
        Self {
            deployment: DeploymentRecord {
                id: row.id.into(),
                application_id: row.application_id.into(),
                job_id: row.job_id.into(),
                kind: DeploymentKind::parse(&row.kind),
                rollback_of: row.rollback_of.map(Id::from),
                commit_sha: row.commit_sha,
                git_tag: row.git_tag,
                image_ref: row.image_ref,
                image_id: row.image_id,
                created_by: row.created_by.map(Id::from),
                created_at: row.created_at,
                status: JobStatus::parse(&row.status),
                error_code: row.error_code,
                started_at: row.started_at,
                finished_at: row.finished_at,
            },
            application_name: row.application_name,
            project_id: row.project_id.into(),
            project_name: row.project_name,
            environment_name: row.environment_name,
        }
    }
}
