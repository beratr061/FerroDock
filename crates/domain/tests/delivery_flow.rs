#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ApplicationRepo;
use ferrodock_db::databases::ResourceLimits;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::runtime_config::{ContainerOptions, RuntimeConfigService, WorkloadInput};
use ferrodock_domain::variables::{
    SharedRepos, SharedScope, SharedVariableService, VariableInput, VariableScope, VariableService,
    VariableSet, effective_variables,
};
use sqlx::PgPool;

fn input(key: &str, value: &str, secret: bool, scope: VariableScope) -> VariableInput {
    VariableInput {
        key: key.to_owned(),
        value: Some(value.to_owned()),
        secret,
        scope,
    }
}

fn shared_service(store: &Arc<PgStore>) -> AppResult<SharedVariableService> {
    let repos = SharedRepos {
        variables: store.clone(),
        applications: store.clone(),
        projects: store.clone(),
    };
    let audit = AuditLog::new(store.clone());
    Ok(SharedVariableService::new(repos, common::secrets()?, audit))
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn shared_variables_reach_the_deployment(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let app = applications::application_in(&store, actor, "Shop").await?;
    let record = ApplicationRepo::find(store.as_ref(), owner.organization_id, app)
        .await?
        .ok_or_else(|| AppError::internal("application"))?;
    let shared = shared_service(&store)?;
    let project = SharedScope::Project(record.project_id);
    let runtime = VariableScope::Runtime;
    let saved = shared
        .replace(actor, project, vec![input("PASS", "s3cret", true, runtime)])
        .await?;
    assert!(saved[0].value.is_none());
    assert_eq!(shared.reveal(actor, project, "PASS").await?, "s3cret");
    let environment = SharedScope::Environment(record.environment_id);
    assert!(shared.list(&owner, environment).await?.is_empty());
    let foreign = shared.list(&owner, SharedScope::Project(Id::new())).await;
    assert_eq!(foreign.err().map(|e| e.code()), Some("PROJECT_NOT_FOUND"));

    let variables = VariableService::new(
        (store.clone(), store.clone()),
        common::secrets()?,
        AuditLog::new(store.clone()),
    );
    let rows = vec![
        input("MODE", "prod", false, VariableScope::Build),
        input("URL", "pg://${{project.PASS}}", false, VariableScope::All),
    ];
    let set = VariableSet {
        application_id: app,
        preview: false,
    };
    variables.replace(actor, set, rows).await?;
    let secrets = common::secrets()?;
    let resolve = || effective_variables(store.as_ref(), &secrets, owner.organization_id, &record);
    let effective = resolve().await?;
    let url = ("URL".to_owned(), "pg://s3cret".to_owned());
    assert_eq!(effective.runtime.first(), Some(&url));
    assert_eq!(effective.build_secrets, [url]);
    assert_eq!(effective.build_arguments[0].0, "MODE");

    shared.replace(actor, project, vec![]).await?;
    let missing = resolve().await.err().map(|error| error.code());
    assert_eq!(missing, Some("VARIABLE_REFERENCE_UNKNOWN"));
    Ok(())
}

fn workload(cap_add: &[&str]) -> WorkloadInput {
    WorkloadInput {
        limits: ResourceLimits::default(),
        stop_grace_seconds: 15,
        health: None,
        options: ContainerOptions {
            cap_add: cap_add.iter().map(|name| (*name).to_owned()).collect(),
            shm_size_mb: Some(128),
            ..ContainerOptions::default()
        },
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn files_are_sealed_and_capabilities_need_an_admin(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let admin = Actor {
        principal: &owner,
        ip_address: None,
    };
    let app = applications::application_in(&store, admin, "Shop").await?;
    let configs = RuntimeConfigService::new(
        (store.clone(), store.clone()),
        common::secrets()?,
        AuditLog::new(store.clone()),
    );
    let developer = Principal {
        role: Role::Developer,
        ..owner.clone()
    };
    let actor = Actor {
        principal: &developer,
        ip_address: None,
    };
    let refused = configs
        .replace_workload(actor, app, workload(&["NET_ADMIN"]))
        .await;
    assert_eq!(refused.err().map(|e| e.code()), Some("FORBIDDEN"));
    configs
        .replace_workload(admin, app, workload(&["NET_ADMIN"]))
        .await?;
    let kept = configs
        .replace_workload(actor, app, workload(&["NET_ADMIN"]))
        .await?;
    assert_eq!(kept.options.shm_size_mb, Some(128));
    assert_eq!(configs.workload(&owner, app).await?, kept);

    configs
        .save_file(actor, app, "/etc//app/a.yml", "a: 1")
        .await?;
    let files = configs
        .save_file(actor, app, "/etc/app/a.yml", "a: 22")
        .await?;
    assert_eq!((files.len(), files[0].size_bytes), (1, 5));
    assert_eq!(
        configs.read_file(actor, app, "/etc/app/a.yml").await?,
        "a: 22"
    );
    for path in ["/proc/x", "relative", "/a/../b", "/etc/hosts"] {
        assert!(
            configs.save_file(actor, app, path, "").await.is_err(),
            "{path}"
        );
    }
    let viewer = Principal {
        role: Role::Viewer,
        ..owner.clone()
    };
    let reader = Actor {
        principal: &viewer,
        ip_address: None,
    };
    assert!(
        configs
            .read_file(reader, app, "/etc/app/a.yml")
            .await
            .is_err()
    );
    configs.delete_file(actor, app, "/etc/app/a.yml").await?;
    assert!(configs.files(&owner, app).await?.is_empty());
    Ok(())
}
