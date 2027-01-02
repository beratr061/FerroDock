use std::sync::Arc;

use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog, AuditQuery};
use ferrodock_domain::auth::{AuthRepos, AuthService, Principal, Role, SetupInput};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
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

fn page(resource_type: Option<&str>, before: Option<Id>) -> AuditQuery {
    AuditQuery {
        resource_type: resource_type.map(str::to_owned),
        actor_id: None,
        before,
        limit: 1,
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn audit_trail_pages_newest_first_for_admins(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let principal = owner(&store).await?;
    let actor = Actor {
        principal: &principal,
        ip_address: Some("203.0.113.7"),
    };
    let audit = AuditLog::new(store.clone());
    let projects = ProjectService::new(store.clone(), audit.clone());
    for name in ["First", "Second"] {
        let input = NewProjectInput {
            name: name.to_owned(),
            description: None,
        };
        projects.create(actor, input).await?;
    }

    let (newest, more) = audit.list(&principal, page(Some("project"), None)).await?;
    assert!(more);
    assert_eq!(newest.len(), 1);
    assert_eq!(newest[0].actor_email.as_deref(), Some("owner@example.com"));
    assert_eq!(newest[0].ip_address.as_deref(), Some("203.0.113.7"));
    let (older, more) = audit
        .list(&principal, page(Some("project"), Some(newest[0].id)))
        .await?;
    assert!(!more);
    assert_ne!(older[0].id, newest[0].id);

    let viewer = Principal {
        role: Role::Developer,
        ..principal.clone()
    };
    let denied = audit.list(&viewer, page(None, None)).await;
    assert_eq!(denied.err().map(|e| e.code()), Some("FORBIDDEN"));
    Ok(())
}
