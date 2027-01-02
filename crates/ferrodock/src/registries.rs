use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::registries::{RegistryService, RegistryVault};
use ferrodock_engine::deploy::DeployContext;

pub fn vault(store: &PgStore, secrets: &SecretBox) -> Arc<RegistryVault> {
    Arc::new(RegistryVault::new(Arc::new(store.clone()), secrets.clone()))
}

pub fn service(store: &PgStore, deploy: &DeployContext, audit: &AuditLog) -> RegistryService {
    let vault = vault(store, &deploy.secrets);
    RegistryService::new(vault, deploy.fleet.clone(), audit.clone())
}
