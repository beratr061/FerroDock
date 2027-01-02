mod common;

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{ApplicationRepo, DomainRepo};
use ferrodock_domain::applications::{ApplicationService, ApplicationServiceParts, Runtime};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::deployments::{DeploymentRepos, DeploymentService};
use ferrodock_domain::domains::{DomainService, DomainSettings};
use ferrodock_domain::git_connections::{GitConnections, GitHosts};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::templates::{AddressChoice, InstallInput, TemplateParts, TemplateService};
use ferrodock_domain::variables::VariableService;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::realtime::Hub;
use ferrodock_infra::template_catalog::TemplateCatalog;
use serde_json::json;
use sqlx::PgPool;

const COMPOSE: &str = "services:
  blog:
    image: ghost:6
    environment:
      - SERVICE_URL_BLOG_2368
      - MAIL_PASSWORD=${MAIL_PASSWORD:?}
      - THEME=${THEME:-casper}
";

fn catalog() -> AppResult<TemplateCatalog> {
    let directory = std::env::temp_dir().join(format!("fd-catalog-{}", Id::new()));
    std::fs::create_dir_all(&directory).map_err(AppError::internal)?;
    let entry = json!({ "blog": { "slogan": "A blog", "compose": STANDARD.encode(COMPOSE) } });
    std::fs::write(directory.join("templates.json"), entry.to_string())
        .map_err(AppError::internal)?;
    TemplateCatalog::new("http://127.0.0.1:9/", &directory, "test")
}

fn service(store: &Arc<PgStore>) -> AppResult<(TemplateService, ApplicationService)> {
    let audit = AuditLog::new(store.clone());
    let secrets = common::secrets()?;
    let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None));
    let connections =
        GitConnections::new(store.clone(), secrets.clone(), GitHosts::new("test")?, None);
    let runtime = Runtime::new(fleet.clone(), std::env::temp_dir());
    let applications = ApplicationService::new(ApplicationServiceParts {
        repo: store.clone(),
        secrets: secrets.clone(),
        audit: audit.clone(),
        runtime,
        connections,
        jobs: store.clone(),
    });
    let settings = DomainSettings {
        public_ip: Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))),
        panel_host: None,
    };
    let deployments = DeploymentRepos {
        deployments: store.clone(),
        applications: store.clone(),
        jobs: store.clone(),
    };
    let logs = DeployLogs::new(std::env::temp_dir().join("ferrodock-template-logs"));
    let repos = (store.clone() as _, store.clone() as _);
    let parts = TemplateParts {
        catalog: catalog()?,
        applications: applications.clone(),
        variables: VariableService::new((store.clone(), store.clone()), secrets, audit.clone()),
        domains: DomainService::new(repos, fleet, settings, audit.clone()),
        deployments: DeploymentService::new(deployments, logs, audit, Hub::new()),
    };
    Ok((TemplateService::new(parts), applications))
}

fn install(settings: Vec<(String, String)>, host: Option<&str>) -> InstallInput {
    InstallInput {
        template_id: "blog".to_owned(),
        name: "Blog".to_owned(),
        server_id: None,
        addresses: vec![AddressChoice {
            service: "blog".to_owned(),
            port: 2368,
            path: None,
            host: host.map(str::to_owned),
            https: true,
        }],
        settings,
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_template_becomes_an_application_or_leaves_nothing(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let input = NewProjectInput {
        name: "Shop".to_owned(),
        description: None,
    };
    let project = ProjectService::new(store.clone(), AuditLog::new(store.clone()))
        .create(actor, input)
        .await?;
    let environment_id = project.environments[0].id;
    let (templates, applications) = service(&store)?;

    let detail = templates.get("blog").await?;
    assert_eq!(detail.addresses[0].port, Some(2368));
    let missing = templates
        .install(actor, environment_id, install(Vec::new(), None))
        .await;
    let code = missing.err().map(|error| error.code());
    assert_eq!(code, Some("TEMPLATE_SETTING_REQUIRED"));

    let given = vec![("MAIL_PASSWORD".to_owned(), "secret".to_owned())];
    let invalid = install(given.clone(), Some("not a host"));
    assert!(
        templates
            .install(actor, environment_id, invalid)
            .await
            .is_err()
    );
    let left = store
        .list_for_project(owner.organization_id, project.id)
        .await?;
    assert!(left.is_empty());

    let blog = templates
        .install(actor, environment_id, install(given, None))
        .await?;
    let domains = DomainRepo::list(store.as_ref(), blog.id).await?;
    assert!(domains[0].host.ends_with("203.0.113.7.sslip.io"));
    assert!(!domains[0].https);
    let content = applications.compose_content(&owner, blog.id).await?;
    assert_eq!(content, COMPOSE);
    Ok(())
}
