#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ApplicationRepo;
use ferrodock_db::jobs::NewJob;
use ferrodock_db::pg::PgStore;
use ferrodock_db::{DeploymentRepo, deployments::DeploymentKind, deployments::NewDeployment};
use ferrodock_domain::applications::{
    ApplicationAction, ApplicationService, ApplicationServiceParts, Runtime,
};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, ProjectAccess, Role};
use ferrodock_domain::git_connections::{GitConnections, GitHosts};
use ferrodock_domain::overview::{OverviewService, ServiceDetails, ServiceState};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use serde_json::json;
use sqlx::PgPool;

struct Panel {
    store: Arc<PgStore>,
    owner: Principal,
    fleet: Fleet,
}

impl Panel {
    async fn new(pool: PgPool) -> AppResult<Self> {
        let store = Arc::new(PgStore::from_pool(pool));
        let owner = common::sign_up_owner(&store).await?;
        let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None));
        Ok(Self {
            store,
            owner,
            fleet,
        })
    }

    fn actor(&self) -> Actor<'_> {
        acting(&self.owner)
    }
}

fn acting(principal: &Principal) -> Actor<'_> {
    Actor {
        principal,
        ip_address: None,
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error: AppError| error.code())
}

fn application_service(panel: &Panel) -> AppResult<ApplicationService> {
    let hosts = GitHosts::new("test")?;
    let connections = GitConnections::new(panel.store.clone(), common::secrets()?, hosts, None);
    Ok(ApplicationService::new(ApplicationServiceParts {
        repo: panel.store.clone(),
        secrets: common::secrets()?,
        audit: AuditLog::new(panel.store.clone()),
        runtime: Runtime::new(panel.fleet.clone(), std::env::temp_dir()),
        connections,
        jobs: panel.store.clone(),
    }))
}

async fn queue_deployment(panel: &Panel, application_id: Id) -> AppResult<()> {
    let job = NewJob {
        organization_id: Some(panel.owner.organization_id),
        kind: "deployment".to_owned(),
        queue: "overview-test".to_owned(),
        group_key: None,
        payload: json!({}),
    };
    let deployment = NewDeployment {
        id: Id::new(),
        application_id,
        kind: DeploymentKind::Deploy,
        rollback_of: None,
        created_by: None,
        commit_sha: None,
        git_tag: None,
        job,
    };
    DeploymentRepo::create(&*panel.store, deployment)
        .await
        .map(|_| ())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn the_overview_shows_only_reachable_projects(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let actor = panel.actor();
    let shop = applications::application_in(&panel.store, actor, "Shop").await?;
    let blog = applications::application_in(&panel.store, actor, "Blog").await?;
    queue_deployment(&panel, shop).await?;
    queue_deployment(&panel, blog).await?;
    let overview = OverviewService::new(panel.store.clone(), panel.fleet.clone());

    let everything = overview.services(&panel.owner).await?;
    assert_eq!(everything.len(), 2);
    for found in &everything {
        assert_eq!(found.state, ServiceState::Deploying);
        assert!(matches!(
            &found.details,
            ServiceDetails::Application { location, .. } if location == "nginx"
        ));
    }

    let organization = panel.owner.organization_id;
    let record = ApplicationRepo::find(&*panel.store, organization, shop).await?;
    let project = record.map(|record| record.project_id).unwrap_or_default();
    let limited = Principal {
        role: Role::Developer,
        projects: ProjectAccess::Only(vec![project]),
        ..panel.owner.clone()
    };
    let seen = overview.services(&limited).await?;
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].service.id, shop);
    let recent = overview.recent_deployments(&limited, None).await?;
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].deployment.application_id, shop);
    assert_eq!(recent[0].project_name, "Shop");
    let newest = overview.recent_deployments(&panel.owner, Some(1)).await?;
    assert_eq!(newest.len(), 1);
    assert_eq!(newest[0].deployment.application_id, blog);

    let stranger = Principal {
        organization_id: Id::new(),
        ..panel.owner.clone()
    };
    assert!(overview.services(&stranger).await?.is_empty());
    assert!(
        overview
            .recent_deployments(&stranger, None)
            .await?
            .is_empty()
    );
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn actions_need_a_role_and_no_running_deployment(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let id = applications::application_in(&panel.store, panel.actor(), "Shop").await?;
    let service = application_service(&panel)?;
    let viewer = Principal {
        role: Role::Viewer,
        ..panel.owner.clone()
    };
    let refused = service
        .act(acting(&viewer), id, ApplicationAction::Stop)
        .await;
    assert_eq!(code(refused), Some("FORBIDDEN"));
    queue_deployment(&panel, id).await?;
    let busy = service
        .act(panel.actor(), id, ApplicationAction::Restart)
        .await;
    assert_eq!(code(busy), Some("APPLICATION_DEPLOYING"));
    Ok(())
}
