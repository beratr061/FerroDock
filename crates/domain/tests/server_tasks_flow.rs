#[path = "common/applications.rs"]
mod applications;
mod common;
#[path = "common/servers.rs"]
mod fixture;

use ferrodock_core::{AppResult, Id};
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::scheduled_tasks::{
    ScheduledTaskParts, ScheduledTaskService, TaskInput, TaskTarget,
};
use ferrodock_domain::servers::ServerInput;
use ferrodock_infra::deploy_log::DeployLogs;
use fixture::{Panel, acting, code, server};
use sqlx::PgPool;

fn service(panel: &Panel) -> ScheduledTaskService {
    ScheduledTaskService::new(ScheduledTaskParts {
        tasks: panel.store.clone(),
        runs: panel.store.clone(),
        applications: panel.store.clone(),
        fleet: panel.fleet.clone(),
        jobs: panel.store.clone(),
        logs: DeployLogs::new(std::env::temp_dir().join(format!("fd-tasks-{}", Id::new()))),
        audit: AuditLog::new(panel.store.clone()),
    })
}

fn nightly() -> TaskInput {
    TaskInput {
        name: "Nightly".to_owned(),
        command: "apt-get update".to_owned(),
        service: Some("ignored".to_owned()),
        schedule: "0 3 * * *".to_owned(),
        timezone: "UTC".to_owned(),
        timeout_seconds: 60,
        enabled: true,
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn host_commands_need_an_owner_and_an_allowed_terminal(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let (tasks, organization_id) = (service(&panel), panel.owner.organization_id);
    let on = |server_id| TaskTarget::Host {
        organization_id,
        server_id,
    };
    let refused = tasks.create(panel.actor(), on(None), nightly()).await;
    assert_eq!(code(refused), Some("SERVER_TERMINAL_DISABLED"));
    panel
        .servers
        .set_panel_terminal(panel.actor(), true)
        .await?;
    let task = tasks.create(panel.actor(), on(None), nightly()).await?;
    assert_eq!((task.target, task.service), (on(None), None));
    let repeated = tasks.create(panel.actor(), on(None), nightly()).await;
    assert_eq!(code(repeated), Some("TASK_EXISTS"));

    let id = panel.server("web").await?;
    let blocked = tasks.create(panel.actor(), on(Some(id)), nightly()).await;
    assert_eq!(code(blocked), Some("SERVER_TERMINAL_DISABLED"));
    panel.make_ready(id).await?;
    let key = panel.servers.owned(&panel.owner, id).await?.ssh_key_id;
    let allowed = ServerInput {
        terminal_enabled: true,
        ..server("web", key)
    };
    panel.servers.update(panel.actor(), id, allowed).await?;
    let remote = tasks.create(panel.actor(), on(Some(id)), nightly()).await?;
    assert_eq!(remote.target, on(Some(id)));
    panel.servers.delete(panel.actor(), id, false).await?;
    let gone = tasks.run_now(panel.actor(), remote.id).await;
    assert_eq!(code(gone), Some("TASK_NOT_FOUND"));

    let admin = Principal {
        role: Role::Admin,
        ..panel.owner.clone()
    };
    let hidden = tasks.run_now(acting(&admin), task.id).await;
    assert_eq!(code(hidden), Some("TASK_NOT_FOUND"));
    assert_eq!(code(tasks.list(&admin, on(None)).await), Some("FORBIDDEN"));
    assert_eq!(tasks.list(&panel.owner, on(None)).await?.len(), 1);

    let shop = applications::application_in(&panel.store, panel.actor(), "Shop").await?;
    let shop = TaskTarget::Application(shop);
    assert!(tasks.list(&panel.owner, shop).await?.is_empty());
    assert_eq!(panel.notices.seen(), []);
    Ok(())
}
