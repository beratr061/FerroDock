mod common;
#[path = "common/servers.rs"]
mod fixture;

use ferrodock_core::notice::NoticeKind;
use ferrodock_core::{AppResult, Id};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::servers::ServerStatus;
use fixture::{Panel, acting, code, key};
use sqlx::PgPool;

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn keys_are_sealed_and_stay_while_a_server_uses_them(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let id = panel.server("web").await?;
    let keys = panel.servers.ssh_keys(&panel.owner).await?;
    assert!(keys[0].public_key.starts_with("ssh-ed25519 "));
    assert!(!keys[0].private_enc.contains("PRIVATE KEY"));
    let refused = panel
        .servers
        .delete_ssh_key(panel.actor(), keys[0].id)
        .await;
    assert_eq!(code(refused), Some("SSH_KEY_IN_USE"));
    let broken = key("broken", Some("not a key"));
    assert_eq!(
        code(panel.servers.add_ssh_key(panel.actor(), broken).await),
        Some("SSH_KEY_INVALID")
    );
    panel.servers.delete(panel.actor(), id, false).await?;
    panel
        .servers
        .delete_ssh_key(panel.actor(), keys[0].id)
        .await
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn only_owners_of_the_organization_manage_a_server(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let id = panel.server("web").await?;
    let admin = Principal {
        role: Role::Admin,
        ..panel.owner.clone()
    };
    let stranger = Principal {
        organization_id: Id::new(),
        ..panel.owner.clone()
    };
    let servers = &panel.servers;
    assert_eq!(servers.list(&admin).await?.len(), 1);
    assert!(servers.list(&stranger).await?.is_empty());
    assert_eq!(
        code(servers.delete(acting(&admin), id, true).await),
        Some("FORBIDDEN")
    );
    assert_eq!(code(servers.ssh_keys(&admin).await), Some("FORBIDDEN"));
    assert_eq!(
        code(servers.hardening(acting(&admin), None).await),
        Some("FORBIDDEN")
    );
    assert_eq!(
        code(servers.check(acting(&stranger), id).await),
        Some("SERVER_NOT_FOUND")
    );
    let reached = panel
        .fleet
        .owned_host(stranger.organization_id, Some(id))
        .await;
    assert_eq!(code(reached), Some("SERVER_NOT_FOUND"));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_lost_server_is_reported_once(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let id = panel.server("web").await?;
    let servers = &panel.servers;
    servers.connection_lost(id, "SERVER_UNREACHABLE").await?;
    assert_eq!(panel.notices.seen(), []);
    assert!(servers.watched().await?.is_empty());
    panel.make_ready(id).await?;
    for _ in 0..2 {
        servers.connection_lost(id, "SERVER_UNREACHABLE").await?;
    }
    assert_eq!(panel.notices.seen(), [NoticeKind::ServerUnreachable]);
    let lost = servers.owned(&panel.owner, id).await?;
    assert_eq!(lost.status, ServerStatus::Failed);
    assert_eq!(lost.error_code.as_deref(), Some("SERVER_UNREACHABLE"));
    assert_eq!(servers.watched().await?.len(), 1);
    assert_eq!(
        code(
            panel
                .fleet
                .require_ready(panel.owner.organization_id, Some(id))
                .await
        ),
        Some("SERVER_NOT_READY")
    );
    Ok(())
}
