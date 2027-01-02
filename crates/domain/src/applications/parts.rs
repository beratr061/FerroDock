use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_db::{ApplicationRepo, JobQueue};

use super::runtime::Runtime;
use crate::audit::AuditLog;
use crate::git_connections::GitConnections;

pub struct ApplicationServiceParts {
    pub repo: Arc<dyn ApplicationRepo>,
    pub secrets: SecretBox,
    pub audit: AuditLog,
    pub runtime: Runtime,
    pub connections: GitConnections,
    pub jobs: Arc<dyn JobQueue>,
}

impl std::fmt::Debug for ApplicationServiceParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApplicationServiceParts")
    }
}
