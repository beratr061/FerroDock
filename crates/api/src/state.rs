use std::sync::Arc;

use async_trait::async_trait;
use ferrodock_core::AppResult;
use ferrodock_domain::applications::ApplicationService;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::auth::AuthService;
use ferrodock_domain::backups::BackupService;
use ferrodock_domain::cleanup::CleanupService;
use ferrodock_domain::databases::DatabaseService;
use ferrodock_domain::deployments::DeploymentService;
use ferrodock_domain::domains::DomainService;
use ferrodock_domain::git_connections::GitConnectionService;
use ferrodock_domain::monitoring::MonitoringService;
use ferrodock_domain::notifications::NotificationService;
use ferrodock_domain::organizing::{DatabaseOrganizer, OrganizingService};
use ferrodock_domain::overview::OverviewService;
use ferrodock_domain::previews::PreviewService;
use ferrodock_domain::projects::ProjectService;
use ferrodock_domain::registries::RegistryService;
use ferrodock_domain::runtime_config::RuntimeConfigService;
use ferrodock_domain::scheduled_backups::ScheduledBackupService;
use ferrodock_domain::scheduled_tasks::ScheduledTaskService;
use ferrodock_domain::servers::{Fleet, ServerService};
use ferrodock_domain::teams::TeamService;
use ferrodock_domain::templates::TemplateService;
use ferrodock_domain::terminal::TerminalService;
use ferrodock_domain::variables::{SharedVariableService, VariableService};
use ferrodock_domain::webhooks::{ConnectedWebhooks, WebhookService};
use ferrodock_engine::updater::UpdateLauncher;
use ferrodock_infra::realtime::Hub;

#[async_trait]
pub trait HealthProbe: Send + Sync + 'static {
    async fn database(&self) -> AppResult<()>;
}

#[derive(Debug, Clone)]
pub struct ApiSettings {
    pub secure_cookies: bool,
    pub public_origin: Option<String>,
    pub trust_forwarded_for: bool,
    pub version: &'static str,
}

#[derive(Clone)]
pub struct AppState {
    pub auth: AuthService,
    pub fleet: Fleet,
    pub servers: ServerService,
    pub hub: Hub,
    pub audit: AuditLog,
    pub projects: ProjectService,
    pub applications: ApplicationService,
    pub deployments: DeploymentService,
    pub domains: DomainService,
    pub variables: VariableService,
    pub shared_variables: SharedVariableService,
    pub webhooks: WebhookService,
    pub connected_webhooks: ConnectedWebhooks,
    pub git_connections: GitConnectionService,
    pub previews: PreviewService,
    pub runtime_configs: RuntimeConfigService,
    pub databases: DatabaseService,
    pub scheduled_backups: ScheduledBackupService,
    pub scheduled_tasks: ScheduledTaskService,
    pub cleanup: CleanupService,
    pub monitoring: MonitoringService,
    pub notifications: NotificationService,
    pub registries: RegistryService,
    pub overview: OverviewService,
    pub organizing: OrganizingService,
    pub database_organizer: DatabaseOrganizer,
    pub templates: TemplateService,
    pub teams: TeamService,
    pub terminal: TerminalService,
    pub backups: BackupService,
    pub updates: UpdateLauncher,
    pub health: Arc<dyn HealthProbe>,
    pub settings: Arc<ApiSettings>,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}
