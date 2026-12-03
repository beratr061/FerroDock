#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_db::BackupPolicyRepo;
use ferrodock_db::backups::PolicyRecord;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::databases::{DatabaseService, DatabaseServiceParts, NewDatabaseInput};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::runtime_config::{
    MountInput, MountKind, RuntimeConfigInput, RuntimeConfigService,
};
use ferrodock_domain::scheduled_backups::{
    BackupTarget, NewDestinationInput, PolicyInput, RetentionLimits, ScheduledBackupParts,
    ScheduledBackupService,
};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

fn backups(store: &Arc<PgStore>) -> AppResult<ScheduledBackupService> {
    let root = std::env::temp_dir().join(format!("fd-db-backups-{}", ferrodock_core::Id::new()));
    Ok(ScheduledBackupService::new(ScheduledBackupParts {
        databases: store.clone(),
        applications: store.clone(),
        runtime_configs: store.clone(),
        destinations: store.clone(),
        policies: store.clone(),
        runs: store.clone(),
        jobs: store.clone(),
        secrets: common::secrets()?,
        audit: AuditLog::new(store.clone()),
        events: Arc::new(common::SilentBus),
        local_root: root,
    }))
}

async fn database(store: &Arc<PgStore>, actor: Actor<'_>) -> AppResult<ferrodock_core::Id> {
    let project = ProjectService::new(store.clone(), AuditLog::new(store.clone()))
        .create(
            actor,
            NewProjectInput {
                name: "Shop".to_owned(),
                description: None,
            },
        )
        .await?;
    let service = DatabaseService::new(DatabaseServiceParts {
        repo: store.clone(),
        jobs: store.clone(),
        fleet: Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
        secrets: common::secrets()?,
        logs: DeployLogs::new(std::env::temp_dir().join("fd-db-logs")),
        audit: AuditLog::new(store.clone()),
        public_host: None,
    });
    let input = NewDatabaseInput {
        name: "Orders".to_owned(),
        engine: "postgres".to_owned(),
        ..NewDatabaseInput::default()
    };
    Ok(service
        .create(actor, project.environments[0].id, input)
        .await?
        .id)
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn schedules_claim_once_and_destinations_stay_protected(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let database_id = database(&store, actor).await?;
    let service = backups(&store)?;

    let developer = Principal {
        role: Role::Developer,
        ..owner.clone()
    };
    let developer_actor = Actor {
        principal: &developer,
        ip_address: None,
    };
    let local = NewDestinationInput {
        name: "Local disk".to_owned(),
        path_prefix: Some("/prod/".to_owned()),
        s3: None,
    };
    let denied = service
        .create_destination(developer_actor, local.clone())
        .await;
    assert_eq!(denied.err().map(|e| e.code()), Some("FORBIDDEN"));
    let destination = service.create_destination(actor, local).await?;
    assert_eq!(destination.path_prefix, "prod");

    let bad = PolicyInput {
        destination_id: destination.id,
        schedule: "every day".to_owned(),
        retention: 7,
        limits: RetentionLimits::default(),
        enabled: true,
    };
    let target = BackupTarget::Database(database_id);
    let rejected = service.set_policy(actor, target.clone(), bad).await;
    assert_eq!(rejected.err().map(|e| e.code()), Some("SCHEDULE_INVALID"));
    let input = PolicyInput {
        destination_id: destination.id,
        schedule: "0 3 * * *".to_owned(),
        retention: 7,
        limits: RetentionLimits::default(),
        enabled: true,
    };
    let policy = service
        .set_policy(actor, target.clone(), input.clone())
        .await?;
    assert!(policy.next_run_at > OffsetDateTime::now_utc());
    let now = OffsetDateTime::now_utc();
    assert_eq!(service.run_due(now).await?, 0);

    let overdue = PolicyRecord {
        target: target.clone(),
        destination_id: destination.id,
        schedule: policy.schedule.clone(),
        retention: 7,
        limits: RetentionLimits::default(),
        enabled: true,
        next_run_at: now - Duration::minutes(5),
    };
    store.save_policy(overdue).await?;
    assert_eq!(service.run_due(now).await?, 1);
    assert_eq!(service.run_due(now).await?, 0);

    let manual = service
        .back_up_now(actor, target.clone(), destination.id)
        .await?;
    assert_eq!(manual.status, "queued");
    let runs = service.runs(&owner, &target).await?;
    assert_eq!(runs.len(), 2);
    let restore = service.restore(actor, manual.id).await;
    assert_eq!(restore.err().map(|e| e.code()), Some("BACKUP_NOT_FOUND"));

    let busy = service.delete_destination(actor, destination.id).await;
    assert_eq!(
        busy.err().map(|e| e.code()),
        Some("BACKUP_DESTINATION_IN_USE")
    );
    let application = applications::application_in(&store, actor, "Billing").await?;
    let wrong = service
        .policy(&owner, &BackupTarget::Database(application))
        .await;
    assert_eq!(wrong.err().map(|e| e.code()), Some("DATABASE_NOT_FOUND"));
    let volume = |name: &str| BackupTarget::Volume {
        application_id: application,
        volume: name.to_owned(),
    };
    let missing = service
        .set_policy(actor, volume("data"), input.clone())
        .await;
    assert_eq!(
        missing.err().map(|e| e.code()),
        Some("BACKUP_VOLUME_NOT_FOUND")
    );
    let mounts = RuntimeConfigInput {
        mounts: vec![MountInput {
            kind: MountKind::Volume,
            source: "data".to_owned(),
            target: "/data".to_owned(),
            read_only: false,
        }],
        ports: vec![],
    };
    RuntimeConfigService::new(
        (store.clone(), store.clone()),
        common::secrets()?,
        AuditLog::new(store.clone()),
    )
    .replace(actor, application, mounts)
    .await?;
    service.set_policy(actor, volume("data"), input).await?;
    let queued = service
        .back_up_now(actor, volume("data"), destination.id)
        .await?;
    assert_eq!(
        service.runs(&owner, &volume("data")).await?[0].id,
        queued.id
    );
    assert_eq!(service.runs(&owner, &target).await?.len(), 2);
    service.remove_policy(actor, &volume("data")).await?;
    service.remove_policy(actor, &target).await?;
    service.delete_destination(actor, destination.id).await?;
    assert!(service.destinations(&owner).await?.is_empty());
    Ok(())
}
