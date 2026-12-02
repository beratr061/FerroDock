use std::sync::Arc;

use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::variables::{SharedRepos, SharedVariableService};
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
