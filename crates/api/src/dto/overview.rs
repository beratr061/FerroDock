use ferrodock_domain::applications::ApplicationAction;
use ferrodock_domain::overview::{RecentDeployment, ServiceDetails, ServiceState, ServiceSummary};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::DeploymentDto;

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServiceKindDto {
    Application,
    Database,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStateDto {
    Running,
    Deploying,
    Unhealthy,
    Stopped,
    Failed,
    NotDeployed,
    Unknown,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ServiceDto {
    pub id: Uuid,
    pub kind: ServiceKindDto,
    pub project_id: Uuid,
    pub environment_id: Uuid,
    pub server_id: Option<Uuid>,
    pub name: String,
    pub source: String,
    pub detail: String,
    pub tags: Vec<String>,
    pub state: ServiceStateDto,
    pub address: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_deployed_at: Option<OffsetDateTime>,
    pub last_deployment_failed: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecentDeploymentDto {
    pub deployment: DeploymentDto,
    pub application_name: String,
    pub project_id: Uuid,
    pub project_name: String,
    pub environment_name: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RecentDeploymentsQuery {
    #[param(minimum = 1, maximum = 50, default = 10)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationActionDto {
    Start,
    Stop,
    Restart,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ApplicationActionRequest {
    pub action: ApplicationActionDto,
}

impl From<ApplicationActionDto> for ApplicationAction {
    fn from(action: ApplicationActionDto) -> Self {
        match action {
            ApplicationActionDto::Start => Self::Start,
            ApplicationActionDto::Stop => Self::Stop,
            ApplicationActionDto::Restart => Self::Restart,
        }
    }
}

impl From<ServiceState> for ServiceStateDto {
    fn from(state: ServiceState) -> Self {
        match state {
            ServiceState::Running => Self::Running,
            ServiceState::Deploying => Self::Deploying,
            ServiceState::Unhealthy => Self::Unhealthy,
            ServiceState::Stopped => Self::Stopped,
            ServiceState::Failed => Self::Failed,
            ServiceState::NotDeployed => Self::NotDeployed,
            ServiceState::Unknown => Self::Unknown,
        }
    }
}

impl From<ServiceSummary> for ServiceDto {
    fn from(summary: ServiceSummary) -> Self {
        let service = summary.service;
        let mut dto = Self {
            id: service.id.as_uuid(),
            kind: ServiceKindDto::Application,
            project_id: service.project_id.as_uuid(),
            environment_id: service.environment_id.as_uuid(),
            server_id: service.server_id.map(|id| id.as_uuid()),
            name: service.name,
            source: String::new(),
            detail: String::new(),
            tags: Vec::new(),
            state: summary.state.into(),
            address: None,
            last_deployed_at: None,
            last_deployment_failed: false,
        };
        match summary.details {
            ServiceDetails::Application {
                source_kind,
                location,
                tags,
                address,
                last_deployed_at,
                last_deployment_failed,
            } => {
                dto.source = source_kind;
                dto.detail = location;
                dto.tags = tags;
                dto.address = address;
                dto.last_deployed_at = last_deployed_at;
                dto.last_deployment_failed = last_deployment_failed;
            }
            ServiceDetails::Database { engine, version } => {
                dto.kind = ServiceKindDto::Database;
                dto.source = engine;
                dto.detail = version;
            }
        }
        dto
    }
}

impl From<RecentDeployment> for RecentDeploymentDto {
    fn from(recent: RecentDeployment) -> Self {
        Self {
            deployment: recent.deployment.into(),
            application_name: recent.application_name,
            project_id: recent.project_id.as_uuid(),
            project_name: recent.project_name,
            environment_name: recent.environment_name,
        }
    }
}
