mod automatic;
mod service;
mod settings;
mod watch;

pub use automatic::{PushResult, PushTrigger};
pub use ferrodock_db::deployments::{
    DeploySettings, DeploymentKind, DeploymentRecord as Deployment,
};
pub use ferrodock_db::jobs::JobStatus as DeploymentStatus;
pub use ferrodock_infra::deploy_log::LogChunk;
pub use service::{DeploymentRepos, DeploymentService};
