#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_db::variables::VariableSet;
use ferrodock_db::{ApplicationRepo, VariableRepo};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, ProjectAccess, Role};
use ferrodock_domain::databases::{DatabaseService, DatabaseServiceParts, NewDatabaseInput};
use ferrodock_domain::deployments::{DeploymentRepos, DeploymentService};
use ferrodock_domain::organizing::{
    CopyTarget, DatabaseOrganizer, OrganizingRepos, OrganizingService, TagDeployment,
};
use ferrodock_domain::projects::{NewProjectInput, Project, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::variables::{VariableInput, VariableScope, VariableService};
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::realtime::Hub;
use sqlx::PgPool;

fn acting(principal: &Principal) -> Actor<'_> {
    Actor {
        principal,
        ip_address: None,
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error| error.code())
}

fn repos(store: &Arc<PgStore>) -> OrganizingRepos {
    OrganizingRepos {
        organizing: store.clone(),
        applications: store.clone(),
    }
}

fn organizing(store: &Arc<PgStore>) -> OrganizingService {
    let deployments = DeploymentRepos {
        deployments: store.clone(),
        applications: store.clone(),
        jobs: store.clone(),
    };
    let logs = DeployLogs::new(std::env::temp_dir().join(format!("fd-tags-{}", Id::new())));
    let audit = AuditLog::new(store.clone());
    let deployments = DeploymentService::new(deployments, logs, audit.clone(), Hub::new());
    OrganizingService::new(repos(store), deployments, audit)
}

async fn project(store: &Arc<PgStore>, actor: Actor<'_>, name: &str) -> AppResult<Project> {
    let input = NewProjectInput {
        name: name.to_owned(),
        description: None,
    };
    ProjectService::new(store.clone(), AuditLog::new(store.clone()))
        .create(actor, input)
        .await
}

async fn placement(store: &Arc<PgStore>, owner: &Principal, id: Id) -> AppResult<(Id, Id)> {
    ApplicationRepo::find(store.as_ref(), owner.organization_id, id)
        .await?
        .map(|application| (application.project_id, application.environment_id))
        .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
}

fn set(application_id: Id) -> VariableSet {
    VariableSet {
        application_id,
        preview: false,
    }
}

fn limited_to(owner: &Principal, project_id: Id) -> Principal {
    Principal {
        role: Role::Developer,
        projects: ProjectAccess::Only(vec![project_id]),
        ..owner.clone()
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn copies_keep_settings_and_stay_inside_reachable_projects(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = acting(&owner);
    let web = applications::application_in(&store, actor, "Shop").await?;
    let staging = project(&store, actor, "Staging").await?;
    let environment_id = staging.environments[0].id;
    let variables = VariableService::new(
        (store.clone(), store.clone()),
        common::secrets()?,
        AuditLog::new(store.clone()),
    );
    let secret = VariableInput {
        key: "TOKEN".to_owned(),
        value: Some("abc".to_owned()),
        secret: true,
        scope: VariableScope::Runtime,
    };
    variables.replace(actor, set(web), vec![secret]).await?;
    let service = organizing(&store);
    service
        .set_tags(actor, web, &["Nightly".to_owned()])
        .await?;

    let target = CopyTarget {
        environment_id,
        name: "Web copy".to_owned(),
    };
    let copy = service
        .clone_application(actor, web, target.clone())
        .await?;
    assert_eq!(copy.tags, ["nightly"]);
    assert_eq!(copy.project_id, staging.id);
    let copied = VariableRepo::list(store.as_ref(), set(copy.id)).await?;
    assert_eq!(copied.len(), 1);
    let again = service.clone_application(actor, web, target.clone()).await;
    assert_eq!(code(again), Some("APPLICATION_EXISTS"));

    let developer = limited_to(&owner, copy.project_id);
    let (_, shop) = placement(&store, &owner, web).await?;
    let outside = service
        .move_application(acting(&developer), copy.id, shop)
        .await;
    assert_eq!(code(outside), Some("FORBIDDEN"));
    let moved = service.move_application(actor, copy.id, shop).await?;
    assert_ne!(moved.project_id, staging.id);
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_tag_deploys_only_what_the_member_can_reach(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = acting(&owner);
    let service = organizing(&store);
    let web = applications::application_in(&store, actor, "Shop").await?;
    let api = applications::application_in(&store, actor, "Office").await?;
    for id in [web, api] {
        service.set_tags(actor, id, &["edge".to_owned()]).await?;
    }
    let (office, _) = placement(&store, &owner, api).await?;
    let developer = limited_to(&owner, office);
    let seen = service.tags(&developer).await?;
    assert_eq!(seen[0].applications, [api]);
    let started = service.deploy_tag(acting(&developer), "edge").await?;
    let one = TagDeployment {
        started: 1,
        refused: 0,
    };
    assert_eq!(started, one);
    let missing = service.deploy_tag(actor, "other").await;
    assert_eq!(code(missing), Some("TAG_NOT_FOUND"));
    let viewer = Principal {
        role: Role::Viewer,
        ..owner.clone()
    };
    let refused = service.deploy_tag(acting(&viewer), "edge").await;
    assert_eq!(code(refused), Some("FORBIDDEN"));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn databases_are_copied_empty_with_new_passwords(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = acting(&owner);
    let shop = project(&store, actor, "Shop").await?;
    let staging = project(&store, actor, "Staging").await?;
    let databases = DatabaseService::new(DatabaseServiceParts {
        repo: store.clone(),
        jobs: store.clone(),
        fleet: Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
        secrets: common::secrets()?,
        logs: DeployLogs::new(std::env::temp_dir().join("ferrodock-copy-logs")),
        audit: AuditLog::new(store.clone()),
        public_host: None,
    });
    let input = NewDatabaseInput {
        name: "Orders".to_owned(),
        engine: "postgres".to_owned(),
        ..NewDatabaseInput::default()
    };
    let orders = databases
        .create(actor, shop.environments[0].id, input)
        .await?;
    let service = DatabaseOrganizer::new(
        repos(&store),
        databases.clone(),
        AuditLog::new(store.clone()),
    );
    let target = CopyTarget {
        environment_id: staging.environments[0].id,
        name: "Orders".to_owned(),
    };
    let copy = service
        .clone_database(actor, orders.id, target.clone())
        .await?;
    assert_eq!(copy.version, orders.version);
    assert_eq!(copy.database_name, orders.database_name);
    let original = databases.credentials(actor, orders.id).await?;
    let fresh = databases.credentials(actor, copy.id).await?;
    assert_ne!(original.password, fresh.password);
    let blocked = service
        .move_database(actor, copy.id, shop.environments[0].id)
        .await;
    assert_eq!(code(blocked), Some("DATABASE_EXISTS"));
    Ok(())
}
