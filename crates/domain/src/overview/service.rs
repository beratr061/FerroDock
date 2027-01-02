use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::OverviewRepo;
use ferrodock_db::jobs::JobStatus;
use ferrodock_db::overview::{
    ApplicationOverview, DatabaseOverview, RecentDeployment, ServiceOverview,
};
use ferrodock_infra::docker::{ContainerPhase, ServiceContainer};
use futures_util::future::join_all;
use time::OffsetDateTime;

use super::state::{ServiceState, application_state, database_state};
use crate::auth::{Principal, ProjectAccess};
use crate::databases::DatabaseStatus;
use crate::servers::Fleet;

const SURVEY_WAIT: Duration = Duration::from_secs(6);
const MAX_RECENT: i64 = 50;
const DEFAULT_RECENT: i64 = 10;

#[derive(Debug, Clone)]
pub enum ServiceDetails {
    Application {
        source_kind: String,
        location: String,
        tags: Vec<String>,
        address: Option<String>,
        last_deployed_at: Option<OffsetDateTime>,
        last_deployment_failed: bool,
    },
    Database {
        engine: String,
        version: String,
    },
}

#[derive(Debug, Clone)]
pub struct ServiceSummary {
    pub service: ServiceOverview,
    pub state: ServiceState,
    pub details: ServiceDetails,
}

#[derive(Default)]
struct Survey {
    reached: HashSet<Option<Id>>,
    phases: HashMap<String, Vec<ContainerPhase>>,
}

impl Survey {
    fn of(&self, service: &ServiceOverview) -> Option<&[ContainerPhase]> {
        if !self.reached.contains(&service.server_id) {
            return None;
        }
        let found = self.phases.get(&service.id.to_string());
        Some(found.map(Vec::as_slice).unwrap_or_default())
    }

    fn add(&mut self, server_id: Option<Id>, containers: Vec<ServiceContainer>) {
        self.reached.insert(server_id);
        for container in containers {
            self.phases
                .entry(container.owner)
                .or_default()
                .push(container.phase);
        }
    }
}

fn application(overview: ApplicationOverview, survey: &Survey) -> ServiceSummary {
    ServiceSummary {
        state: application_state(overview.last_status, survey.of(&overview.service)),
        service: overview.service,
        details: ServiceDetails::Application {
            source_kind: overview.source_kind,
            location: overview.location,
            tags: overview.tags,
            address: overview.address,
            last_deployed_at: overview.last_deployed_at,
            last_deployment_failed: overview.last_status == Some(JobStatus::Failed),
        },
    }
}

fn database(overview: DatabaseOverview, survey: &Survey) -> ServiceSummary {
    let status = DatabaseStatus::parse(&overview.status);
    ServiceSummary {
        state: database_state(status, survey.of(&overview.service)),
        service: overview.service,
        details: ServiceDetails::Database {
            engine: overview.engine,
            version: overview.version,
        },
    }
}

#[derive(Clone)]
pub struct OverviewService {
    repo: Arc<dyn OverviewRepo>,
    fleet: Fleet,
}

impl std::fmt::Debug for OverviewService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OverviewService")
    }
}

impl OverviewService {
    pub fn new(repo: Arc<dyn OverviewRepo>, fleet: Fleet) -> Self {
        Self { repo, fleet }
    }

    pub async fn services(&self, principal: &Principal) -> AppResult<Vec<ServiceSummary>> {
        let organization = principal.organization_id;
        let visible =
            |service: &ServiceOverview| principal.projects.allows(Some(service.project_id));
        let mut applications = self.repo.applications(organization).await?;
        applications.retain(|found| visible(&found.service));
        let mut databases = self.repo.databases(organization).await?;
        databases.retain(|found| visible(&found.service));

        let servers = applications
            .iter()
            .map(|found| found.service.server_id)
            .chain(databases.iter().map(|found| found.service.server_id))
            .collect();
        let survey = self.survey(servers).await;
        Ok(applications
            .into_iter()
            .map(|found| application(found, &survey))
            .chain(databases.into_iter().map(|found| database(found, &survey)))
            .collect())
    }

    pub async fn recent_deployments(
        &self,
        principal: &Principal,
        limit: Option<i64>,
    ) -> AppResult<Vec<RecentDeployment>> {
        let projects = match &principal.projects {
            ProjectAccess::All => None,
            ProjectAccess::Only(allowed) => Some(allowed.as_slice()),
        };
        let limit = limit.unwrap_or(DEFAULT_RECENT).clamp(1, MAX_RECENT);
        self.repo
            .recent_deployments(principal.organization_id, projects, limit)
            .await
    }

    async fn survey(&self, servers: HashSet<Option<Id>>) -> Survey {
        let visits = servers
            .into_iter()
            .map(|server_id| async move { (server_id, self.containers_on(server_id).await) });
        let mut survey = Survey::default();
        for (server_id, containers) in join_all(visits).await {
            match containers {
                Ok(containers) => survey.add(server_id, containers),
                Err(error) => {
                    tracing::warn!(code = error.code(), "service states unavailable");
                }
            }
        }
        survey
    }

    async fn containers_on(&self, server_id: Option<Id>) -> AppResult<Vec<ServiceContainer>> {
        let visit = async {
            let host = self.fleet.host_briefly(server_id).await?;
            host.docker.service_containers().await
        };
        tokio::time::timeout(SURVEY_WAIT, visit)
            .await
            .map_err(|_| AppError::validation("SERVER_UNREACHABLE"))?
    }
}
