mod common;

use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::RegistryRepo;
use ferrodock_db::pg::PgStore;
use ferrodock_db::registries::RegistryRecord;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::registries::{RegistryInput, RegistryService, RegistryVault};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use sqlx::PgPool;
use time::OffsetDateTime;
use zeroize::Zeroizing;

const CLOSED: &str = "127.0.0.1:1";

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error| error.code())
}

fn input(host: &str, password: Option<&str>) -> RegistryInput {
    RegistryInput {
        host: host.to_owned(),
        username: "team".to_owned(),
        password: password.map(|password| Zeroizing::new(password.to_owned())),
        server_id: None,
    }
}

fn record(owner: &Principal, host: &str) -> AppResult<RegistryRecord> {
    Ok(RegistryRecord {
        id: Id::new(),
        organization_id: owner.organization_id,
        server_id: None,
        host: host.to_owned(),
        username: "team".to_owned(),
        password_enc: common::secrets()?.encrypt(b"t0ken")?,
        created_at: OffsetDateTime::now_utc(),
    })
}

fn service(store: &Arc<PgStore>) -> AppResult<(RegistryService, Arc<RegistryVault>, Fleet)> {
    let vault = Arc::new(RegistryVault::new(store.clone(), common::secrets()?));
    let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None))
        .with_registries(vault.clone());
    let audit = AuditLog::new(store.clone());
    let service = RegistryService::new(vault.clone(), fleet.clone(), audit);
    Ok((service, vault, fleet))
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn accounts_are_saved_only_after_a_successful_sign_in(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let (service, ..) = service(&store)?;
    for (input, expected) in [
        (input("not a host", Some("x")), "REGISTRY_HOST_INVALID"),
        (input("ghcr.io", None), "REGISTRY_PASSWORD_REQUIRED"),
        (input(CLOSED, Some("x")), "REGISTRY_UNREACHABLE"),
    ] {
        assert_eq!(code(service.create(actor, input).await), Some(expected));
    }
    assert!(service.list(&owner).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_stored_password_never_follows_the_account_to_another_registry(
    pool: PgPool,
) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let (service, ..) = service(&store)?;
    let stored = record(&owner, "ghcr.io")?;
    store.save_registry(stored.clone()).await?;
    let moved = service.update(actor, stored.id, input(CLOSED, None)).await;
    assert_eq!(code(moved), Some("REGISTRY_PASSWORD_REQUIRED"));
    let twice = store.save_registry(record(&owner, "ghcr.io")?).await;
    assert_eq!(code(twice), Some("ALREADY_EXISTS"));
    service.delete(actor, stored.id).await?;
    assert!(service.list(&owner).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn only_admins_of_the_owning_organization_reach_an_account(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let (service, vault, fleet) = service(&store)?;
    let stored = record(&owner, "ghcr.io")?;
    store.save_registry(stored.clone()).await?;
    let developer = Principal {
        role: Role::Developer,
        ..owner.clone()
    };
    let stranger = Principal {
        organization_id: Id::new(),
        ..owner.clone()
    };
    assert_eq!(code(service.list(&developer).await), Some("FORBIDDEN"));
    assert_eq!(
        code(service.check(&stranger, stored.id).await),
        Some("REGISTRY_NOT_FOUND")
    );
    let logins = |organization_id| {
        let vault = vault.clone();
        async move {
            let logins = vault.logins(organization_id).await?;
            AppResult::Ok(format!("{logins:?}"))
        }
    };
    assert!(logins(owner.organization_id).await?.contains("ghcr.io"));
    assert!(!logins(stranger.organization_id).await?.contains("ghcr.io"));
    let host = fleet.signed_in_host(owner.organization_id, None).await?;
    assert!(format!("{:?}", host.docker).contains("ghcr.io"));
    Ok(())
}
