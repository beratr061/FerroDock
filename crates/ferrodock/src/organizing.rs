use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::applications::ApplicationService;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::databases::DatabaseService;
use ferrodock_domain::deployments::DeploymentService;
use ferrodock_domain::domains::DomainService;
use ferrodock_domain::organizing::{DatabaseOrganizer, OrganizingRepos, OrganizingService};
use ferrodock_domain::templates::{TemplateParts, TemplateService};
use ferrodock_domain::variables::VariableService;
use ferrodock_infra::template_catalog::TemplateCatalog;

use crate::git::USER_AGENT;

pub struct ProjectServices {
    pub deployments: DeploymentService,
    pub applications: ApplicationService,
    pub variables: VariableService,
    pub domains: DomainService,
    pub databases: DatabaseService,
}

fn repos(store: &PgStore) -> OrganizingRepos {
    OrganizingRepos {
        organizing: Arc::new(store.clone()),
        applications: Arc::new(store.clone()),
    }
}

impl ProjectServices {
    pub fn organizing(&self, store: &PgStore, audit: &AuditLog) -> OrganizingService {
        OrganizingService::new(repos(store), self.deployments.clone(), audit.clone())
    }

    pub fn database_organizer(&self, store: &PgStore, audit: &AuditLog) -> DatabaseOrganizer {
        DatabaseOrganizer::new(repos(store), self.databases.clone(), audit.clone())
    }

    pub fn templates(&self, config: &AppConfig) -> AppResult<TemplateService> {
        Ok(TemplateService::new(TemplateParts {
            catalog: TemplateCatalog::new(&config.templates_url, &config.data_dir, USER_AGENT)?,
            applications: self.applications.clone(),
            variables: self.variables.clone(),
            domains: self.domains.clone(),
            deployments: self.deployments.clone(),
        }))
    }
}
