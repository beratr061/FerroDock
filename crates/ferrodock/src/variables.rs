use std::sync::Arc;

use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::runtime_config::RuntimeConfigService;
use ferrodock_domain::variables::{SharedRepos, SharedVariableService, VariableService};
use ferrodock_engine::deploy::DeployContext;

pub fn shared(store: &PgStore, deploy: &DeployContext, audit: AuditLog) -> SharedVariableService {
    let shared = Arc::new(store.clone());
    let repos = SharedRepos {
        variables: shared.clone(),
        applications: shared.clone(),
        projects: shared,
    };
    SharedVariableService::new(repos, deploy.secrets.clone(), audit)
}

pub fn application(store: &PgStore, deploy: &DeployContext, audit: AuditLog) -> VariableService {
    let repos = (Arc::new(store.clone()) as _, Arc::new(store.clone()) as _);
    VariableService::new(repos, deploy.secrets.clone(), audit)
}

pub fn runtime_configs(
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> RuntimeConfigService {
    let repos = (Arc::new(store.clone()) as _, Arc::new(store.clone()) as _);
    RuntimeConfigService::new(repos, deploy.secrets.clone(), audit)
}
