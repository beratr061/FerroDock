use std::sync::Arc;

use async_trait::async_trait;
use ferrodock_api::{ApiSettings, AppState, HealthProbe};
use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::EventBus;
use ferrodock_core::notice::Notice;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::applications::{ApplicationService, ApplicationServiceParts, Runtime};
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::auth::{AuthRepos, AuthService};
use ferrodock_engine::backup::BackupContext;
use ferrodock_engine::databases::DatabaseContext;
use ferrodock_engine::scheduled_backups::BackupJobContext;
use ferrodock_engine::updater::UpdateLauncher;

use crate::delivery::{deployment_services, domain_service, proxy_routes};
use crate::git::GitServices;
use crate::organizing::ProjectServices;
use crate::{
    backups, cleanup, databases as database_wiring, git, monitoring, notifications,
    scheduled_tasks, servers,
};
use ferrodock_domain::overview::OverviewService;
use ferrodock_domain::projects::ProjectService;
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::teams::TeamService;
use ferrodock_domain::terminal::TerminalService;
use ferrodock_domain::webhooks::WebhookService;
use ferrodock_engine::deploy::DeployContext;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::realtime::Hub;
use time::Duration;
use tokio::sync::mpsc;

#[derive(Debug)]
struct DatabaseProbe(PgStore);

#[async_trait]
impl HealthProbe for DatabaseProbe {
    async fn database(&self) -> AppResult<()> {
        self.0.ping().await
    }
}

pub struct Wired {
    pub state: AppState,
    pub store: PgStore,
    pub deploy: DeployContext,
    pub backup: BackupContext,
    pub databases: DatabaseContext,
    pub backup_jobs: BackupJobContext,
    pub events: Arc<dyn EventBus>,
    pub notices: mpsc::Receiver<Notice>,
}

pub async fn connect(config: &AppConfig) -> AppResult<PgStore> {
    let store = PgStore::connect(
        config.database_url.expose(),
        config.database_max_connections,
    )
    .await?;
    store.migrate().await?;
    Ok(store)
}

pub async fn migrate_only(config: &AppConfig) -> AppResult<()> {
    let store = connect(config).await?;
    store.close().await;
    tracing::info!("database migrations applied");
    Ok(())
}

fn auth_service(config: &AppConfig, store: &PgStore, deploy: &DeployContext) -> AuthService {
    let shared = Arc::new(store.clone());
    let repos = AuthRepos {
        identity: shared.clone(),
        sessions: shared.clone(),
        api_keys: shared.clone(),
        audit: shared.clone(),
        login_attempts: shared.clone(),
        teams: shared,
    };
    let session_ttl = Duration::hours(i64::from(config.session_ttl_hours));
    AuthService::new(repos, deploy.events.clone(), session_ttl)
        .with_setup_token(config.setup_token.clone())
        .with_secrets(deploy.secrets.clone())
}

fn api_settings(config: &AppConfig) -> ApiSettings {
    ApiSettings {
        secure_cookies: config.secure_cookies,
        public_origin: config.public_url.clone(),
        trust_forwarded_for: config.trust_forwarded_for,
        version: env!("CARGO_PKG_VERSION"),
    }
}

pub fn deployment_logs(config: &AppConfig) -> DeployLogs {
    DeployLogs::new(config.data_dir.join("deployments"))
}

fn deploy_context(
    config: &AppConfig,
    store: &PgStore,
    secrets: SecretBox,
    events: Arc<dyn EventBus>,
) -> AppResult<DeployContext> {
    let docker = DockerEngine::connect_local()?;
    let proxy = proxy_routes(config);
    let fleet = Fleet::local(docker.clone(), proxy.clone()).with_servers(
        (Arc::new(store.clone()), Arc::new(store.clone())),
        secrets.clone(),
        servers::ssh_pool(config),
    );
    let connections = git::connections(config, store, secrets.clone())?;
    Ok(DeployContext {
        fleet,
        docker,
        ssh: None,
        applications: Arc::new(store.clone()),
        deployments: Arc::new(store.clone()),
        variables: Arc::new(store.clone()),
        domains: Arc::new(store.clone()),
        runtime_configs: Arc::new(store.clone()),
        reporter: git::reporter(store, &connections),
        connections,
        proxy,
        secrets,
        logs: deployment_logs(config),
        data_dir: config.data_dir.clone(),
        hub: Hub::new(),
        events,
    })
}

fn application_service(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> ApplicationService {
    let runtime = Runtime::new(deploy.fleet.clone(), config.data_dir.clone());
    ApplicationService::new(ApplicationServiceParts {
        repo: Arc::new(store.clone()),
        secrets: deploy.secrets.clone(),
        audit,
        runtime,
        connections: deploy.connections.clone(),
        jobs: Arc::new(store.clone()),
    })
}

fn project_services(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    databases: &DatabaseContext,
) -> (ProjectServices, WebhookService, GitServices) {
    let audit = AuditLog::new(Arc::new(store.clone()));
    let (deployments, webhooks) = deployment_services(store, deploy, audit.clone());
    let services = ProjectServices {
        deployments,
        applications: application_service(config, store, deploy, audit.clone()),
        variables: crate::variables::application(store, deploy, audit.clone()),
        domains: domain_service(config, store, deploy.fleet.clone(), audit.clone()),
        databases: database_wiring::service(config, store, databases, audit.clone()),
    };
    let served = (&services.deployments, &services.domains, &webhooks);
    let git = git::services(store, deploy, served, &audit);
    (services, webhooks, git)
}

fn app_state(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    databases: &DatabaseContext,
    updates: UpdateLauncher,
) -> AppResult<AppState> {
    let audit = AuditLog::new(Arc::new(store.clone()));
    let auth = auth_service(config, store, deploy);
    let shared = || Arc::new(store.clone());
    let reporting = (audit.clone(), deploy.events.clone());
    let (parts, webhooks, git) = project_services(config, store, deploy, databases);
    Ok(AppState {
        overview: OverviewService::new(shared(), deploy.fleet.clone()),
        organizing: parts.organizing(store, &audit),
        database_organizer: parts.database_organizer(store, &audit),
        templates: parts.templates(config)?,
        auth: auth.clone(),
        fleet: deploy.fleet.clone(),
        servers: servers::service(config, store, deploy, audit.clone()),
        hub: deploy.hub.clone(),
        audit: audit.clone(),
        projects: ProjectService::new(shared(), audit.clone()),
        applications: parts.applications,
        domains: parts.domains,
        shared_variables: crate::variables::shared(store, deploy, audit.clone()),
        variables: parts.variables,
        runtime_configs: crate::variables::runtime_configs(store, deploy, audit.clone()),
        databases: parts.databases,
        scheduled_backups: database_wiring::backup_service(config, store, databases, reporting),
        scheduled_tasks: scheduled_tasks::service(config, store, deploy, audit.clone()),
        cleanup: cleanup::service(config, store, deploy, audit.clone()),
        monitoring: monitoring::service(config, store, deploy, audit.clone()),
        notifications: notifications::service(config, store, deploy.secrets.clone())?,
        deployments: parts.deployments,
        webhooks,
        connected_webhooks: git.webhooks,
        git_connections: git.connections,
        previews: git.previews,
        teams: TeamService::new(shared(), audit.clone()),
        terminal: TerminalService::new(deploy.fleet.clone(), shared(), audit.clone()),
        backups: backups::service(config, store, auth, audit),
        updates,
        health: Arc::new(DatabaseProbe(store.clone())),
        settings: Arc::new(api_settings(config)),
    })
}

pub async fn build(config: &AppConfig) -> AppResult<Wired> {
    let secrets = SecretBox::load_or_create(&config.master_key_path)?;
    let store = connect(config).await?;
    let (events, notices) = notifications::event_bus();
    let deploy = deploy_context(config, &store, secrets.clone(), events.clone())?;
    let backup = backups::context(config, deploy.docker.clone(), secrets)?;
    let updates = crate::update::launcher(config, &store, &deploy, backup.clone())?;
    let databases = database_wiring::context(config, &store, &deploy);
    let state = app_state(config, &store, &deploy, &databases, updates)?;
    let backup_jobs = database_wiring::backup_jobs(config, &store, &databases, events.clone());
    Ok(Wired {
        state,
        store,
        deploy,
        backup,
        databases,
        backup_jobs,
        events,
        notices,
    })
}
