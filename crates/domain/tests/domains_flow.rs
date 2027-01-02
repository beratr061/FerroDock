use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{ApplicationRepo, DomainRepo};
use ferrodock_domain::applications::{
    ApplicationService, ApplicationServiceParts, NewApplicationInput, Runtime, SourceInput,
};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{AuthRepos, AuthService, Principal, SetupInput};
use ferrodock_domain::domains::{
    BasicAuthInput, DomainOptionsInput, DomainService, DomainSettings, NewDomainInput,
};
use ferrodock_domain::git_connections::{GitConnections, GitHosts};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::{DockerEngine, MAINTENANCE_HOST, application_key};
use ferrodock_infra::proxy::ProxyRoutes;
use sqlx::PgPool;
use time::Duration;
use zeroize::Zeroizing;

struct SilentBus;

impl EventBus for SilentBus {
    fn publish(&self, _event: DomainEvent) {}
}

async fn owner(store: &Arc<PgStore>) -> AppResult<Principal> {
    let repos = AuthRepos {
        identity: store.clone(),
        sessions: store.clone(),
        api_keys: store.clone(),
        audit: store.clone(),
        login_attempts: store.clone(),
        accounts: store.clone(),
        teams: store.clone(),
    };
    let auth = AuthService::new(repos, Arc::new(SilentBus), Duration::hours(1));
    let setup = SetupInput {
        email: "owner@example.com".to_owned(),
        name: "Owner".to_owned(),
        password: Zeroizing::new("a-very-long-password".to_owned()),
        organization_name: "Acme".to_owned(),
        locale: "en".to_owned(),
        setup_token: None,
        ip_address: None,
        user_agent: None,
    };
    let signed_in = auth.complete_setup(setup).await?;
    auth.authenticate_session(&signed_in.token).await
}

fn nginx_application(name: &str) -> NewApplicationInput {
    NewApplicationInput {
        name: name.to_owned(),
        description: None,
        source: SourceInput::Image("nginx".to_owned()),
        strategy: None,
        server_id: None,
    }
}

async fn two_applications(store: &Arc<PgStore>, actor: Actor<'_>) -> AppResult<(Id, Id)> {
    let audit = AuditLog::new(store.clone());
    let project_input = NewProjectInput {
        name: "Shop".to_owned(),
        description: None,
    };
    let project = ProjectService::new(store.clone(), audit.clone())
        .create(actor, project_input)
        .await?;
    let runtime = Runtime::new(
        Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
        std::env::temp_dir(),
    );
    let secrets = SecretBox::from_key(&[5u8; 32])?;
    let connections =
        GitConnections::new(store.clone(), secrets.clone(), GitHosts::new("test")?, None);
    let service = ApplicationService::new(ApplicationServiceParts {
        repo: store.clone(),
        secrets,
        audit,
        runtime,
        connections,
        jobs: store.clone(),
    });
    let mut ids = Vec::new();
    for name in ["web", "api"] {
        ids.push(
            service
                .create(actor, project.environments[0].id, nginx_application(name))
                .await?
                .id,
        );
    }
    Ok((ids[0], ids[1]))
}

fn domain(host: &str) -> NewDomainInput {
    NewDomainInput {
        host: host.to_owned(),
        path_prefix: None,
        container_port: 8080,
        https: true,
        service: None,
        basic_auth: None,
        options: DomainOptionsInput::default(),
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn domains_publish_routes_and_stay_unique(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let principal = owner(&store).await?;
    let actor = Actor {
        principal: &principal,
        ip_address: None,
    };
    let (web, api) = two_applications(&store, actor).await?;
    let dir: PathBuf = std::env::temp_dir().join(format!("fd-proxy-{}", Id::new()));
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(ferrodock_core::AppError::internal)?;
    let settings = DomainSettings {
        public_ip: None,
        panel_host: Some("panel.example.com".to_owned()),
    };
    let repos = (
        store.clone() as Arc<dyn DomainRepo>,
        store.clone() as Arc<dyn ApplicationRepo>,
    );
    let domains = DomainService::new(
        repos,
        Fleet::local(
            DockerEngine::connect_local()?,
            ProxyRoutes::new(Some(dir.clone())),
        ),
        settings,
        AuditLog::new(store.clone()),
    );

    let created = domains.add(actor, web, domain("Shop.Example.com")).await?;
    assert_eq!(created.host, "shop.example.com");
    let file = dir.join(format!("app-{}.yml", application_key(web)));
    let routes = tokio::fs::read_to_string(&file).await.unwrap_or_default();
    assert!(routes.contains("Host(`shop.example.com`)"));

    let mut guarded = domain("admin.example.com");
    guarded.basic_auth = Some(BasicAuthInput {
        username: "ops".to_owned(),
        password: Zeroizing::new("long-enough-secret".to_owned()),
    });
    let protected = domains.add(actor, web, guarded).await?;
    assert_eq!(protected.basic_auth_user.as_deref(), Some("ops"));
    let routes = tokio::fs::read_to_string(&file).await.unwrap_or_default();
    assert!(routes.contains("\"ops:$2"));
    assert!(!routes.contains("long-enough-secret"));

    let mut edited = domain("admin.example.com");
    edited.path_prefix = Some("/ops".to_owned());
    edited.options.strip_prefix = true;
    edited.options.redirect_www = true;
    let updated = domains
        .update(actor, (web, protected.id), edited, true)
        .await?;
    assert_eq!(updated.basic_auth_user.as_deref(), Some("ops"));
    assert!(updated.options.redirect_www);
    let routes = tokio::fs::read_to_string(&file).await.unwrap_or_default();
    assert!(routes.contains("Host(`www.admin.example.com`)"));
    assert!(routes.contains("stripPrefix"));
    assert!(routes.contains("\"ops:$2"));
    DomainRepo::set_maintenance(store.as_ref(), web, protected.id, true).await?;
    domains
        .update(
            actor,
            (web, protected.id),
            domain("admin.example.com"),
            true,
        )
        .await?;
    let routes = tokio::fs::read_to_string(&file).await.unwrap_or_default();
    assert!(routes.contains(&format!("http://{MAINTENANCE_HOST}:")));
    assert!(routes.contains("\"ops:$2"));
    domains.remove(actor, web, protected.id).await?;
    assert!(!store.in_maintenance(None).await?);

    let elsewhere = domains.add(actor, api, domain("shop.example.com")).await;
    assert_eq!(elsewhere.err().map(|e| e.code()), Some("DOMAIN_TAKEN"));
    let reserved = domains.add(actor, api, domain("panel.example.com")).await;
    assert_eq!(reserved.err().map(|e| e.code()), Some("DOMAIN_RESERVED"));
    let ip = domains.add(actor, api, domain("192.0.2.1")).await;
    assert_eq!(ip.err().map(|e| e.code()), Some("DOMAIN_HOST_IP"));

    domains.remove(actor, web, created.id).await?;
    assert!(!tokio::fs::try_exists(&file).await.unwrap_or(true));
    let _ = tokio::fs::remove_dir_all(&dir).await;
    Ok(())
}
