mod common;

use std::sync::Arc;

use common::SilentBus;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{
    AcceptInput, AuthService, KeyScope, NewApiKeyInput, Principal, Role, SignInOutcome,
};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::teams::{GrantInput, TeamService};
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::ssh::SshPool;
use sqlx::PgPool;
use time::Duration;
use zeroize::Zeroizing;

const PASSWORD: &str = "another-long-password";

fn acting(principal: &Principal) -> Actor<'_> {
    Actor {
        principal,
        ip_address: None,
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error: AppError| error.code())
}

struct Office {
    owner: Principal,
    fleet: Fleet,
    auth: AuthService,
    teams: TeamService,
    projects: ProjectService,
}

impl Office {
    async fn new(pool: PgPool) -> AppResult<Self> {
        let store = Arc::new(PgStore::from_pool(pool));
        let sockets = SshPool::new(std::env::temp_dir().join("fd-sockets"));
        let repos = common::auth_repos(&store);
        Ok(Self {
            auth: AuthService::new(repos, Arc::new(SilentBus), Duration::hours(1)),
            teams: TeamService::new(store.clone(), AuditLog::new(store.clone())),
            projects: ProjectService::new(store.clone(), AuditLog::new(store.clone())),
            owner: common::sign_up_owner(&store).await?,
            fleet: Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None))
                .with_servers((store.clone(), store.clone()), common::secrets()?, sockets),
        })
    }

    async fn project(&self, name: &str) -> AppResult<Id> {
        let input = NewProjectInput {
            name: name.to_owned(),
            description: None,
        };
        Ok(self.projects.create(acting(&self.owner), input).await?.id)
    }

    async fn invite(&self, inviter: &Principal, grant: GrantInput) -> AppResult<Zeroizing<String>> {
        let email = "Dev@Example.com";
        let created = self.teams.invite(acting(inviter), email, grant).await?;
        Ok(created.token)
    }

    async fn join(&self, token: &str, password: &str) -> AppResult<Principal> {
        let input = AcceptInput {
            token: Zeroizing::new(token.to_owned()),
            name: Some("Dev".to_owned()),
            password: Zeroizing::new(password.to_owned()),
            locale: "en".to_owned(),
            ip_address: None,
            user_agent: None,
        };
        match self.auth.accept_invitation(input).await? {
            SignInOutcome::Signed(signed) => self.auth.authenticate_session(&signed.token).await,
            SignInOutcome::TotpRequired(_) => Err(AppError::unauthorized()),
        }
    }
}

fn grant(role: Role, project_ids: Option<Vec<Id>>) -> GrantInput {
    GrantInput { role, project_ids }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn an_invitation_works_once_and_limits_projects(pool: PgPool) -> AppResult<()> {
    let office = Office::new(pool).await?;
    let owner = &office.owner;
    let (shop, blog) = (office.project("Shop").await?, office.project("Blog").await?);
    let stale = office.invite(owner, grant(Role::Admin, None)).await?;
    let wanted = grant(Role::Developer, Some(vec![shop, Id::new()]));
    let token = office.invite(owner, wanted).await?;
    assert_eq!(
        code(office.join(&stale, PASSWORD).await),
        Some("INVITATION_NOT_FOUND")
    );
    let preview = office.auth.preview_invitation(&token).await?;
    assert!(!preview.account_exists && preview.role == Role::Developer);
    let developer = office.join(&token, PASSWORD).await?;
    assert_eq!(
        code(office.join(&token, PASSWORD).await),
        Some("INVITATION_NOT_FOUND")
    );
    let visible = office.projects.list(&developer).await?;
    assert_eq!(visible.iter().map(|p| p.id).collect::<Vec<_>>(), vec![shop]);
    assert!(
        office
            .teams
            .require_resource(&developer, shop)
            .await
            .is_ok()
    );
    assert!(
        office
            .teams
            .require_resource(&developer, blog)
            .await
            .is_err()
    );
    assert!(
        office
            .teams
            .require_resource(&developer, Id::new())
            .await
            .is_err()
    );
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn roles_cannot_be_raised_above_your_own(pool: PgPool) -> AppResult<()> {
    let office = Office::new(pool).await?;
    let owner = office.owner.clone();
    let token = office.invite(&owner, grant(Role::Admin, None)).await?;
    let admin = office.join(&token, PASSWORD).await?;
    let teams = &office.teams;
    let promote = teams.change_member(acting(&admin), admin.user_id, grant(Role::Owner, None));
    assert_eq!(code(promote.await), Some("FORBIDDEN"));
    let demote = teams.change_member(acting(&admin), owner.user_id, grant(Role::Viewer, None));
    assert_eq!(code(demote.await), Some("FORBIDDEN"));
    assert_eq!(
        code(teams.remove_member(acting(&admin), owner.user_id).await),
        Some("FORBIDDEN")
    );
    let step_down = teams.change_member(acting(&owner), owner.user_id, grant(Role::Admin, None));
    assert_eq!(code(step_down.await), Some("LAST_OWNER"));
    assert_eq!(
        code(teams.remove_member(acting(&owner), owner.user_id).await),
        Some("LAST_OWNER")
    );
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn removal_ends_sessions_and_keys(pool: PgPool) -> AppResult<()> {
    let office = Office::new(pool).await?;
    let owner = &office.owner;
    let token = office.invite(owner, grant(Role::Developer, None)).await?;
    let developer = office.join(&token, PASSWORD).await?;
    let key = NewApiKeyInput {
        name: "ci".to_owned(),
        role: Role::Developer,
        scopes: vec![KeyScope::Read],
        expires_in_days: None,
    };
    let key = office.auth.create_api_key(&developer, key).await?.key;
    let via_key = office.auth.authenticate_api_key(&key).await?;
    assert!(via_key.require_scope(KeyScope::Read).is_ok());
    assert!(via_key.require_scope(KeyScope::Deploy).is_err());
    office
        .teams
        .remove_member(acting(owner), developer.user_id)
        .await?;
    assert!(office.auth.authenticate_api_key(&key).await.is_err());
    let again = office.invite(owner, grant(Role::Viewer, None)).await?;
    assert!(office.auth.preview_invitation(&again).await?.account_exists);
    assert!(office.join(&again, "not-their-password").await.is_err());
    let back = office.join(&again, PASSWORD).await?;
    assert_eq!((back.user_id, back.role), (developer.user_id, Role::Viewer));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn only_the_first_organization_reaches_the_panel_server(pool: PgPool) -> AppResult<()> {
    let office = Office::new(pool).await?;
    let owner = &office.owner;
    let second = office
        .teams
        .create_organization(acting(owner), "Client")
        .await?;
    let first = owner.organization_id;
    assert!(office.fleet.owned_host(first, None).await.is_ok());
    assert_eq!(
        code(office.fleet.require_ready(second, None).await),
        Some("FORBIDDEN")
    );
    let user = office.auth.switch_organization(owner, second).await?;
    assert_eq!(user.active_organization_id, second);
    let guest = Principal {
        organization_id: second,
        owns_panel: false,
        ..owner.clone()
    };
    assert!(office.projects.list(&guest).await?.is_empty());
    assert!(
        office
            .teams
            .create_organization(acting(&guest), "Third")
            .await
            .is_err()
    );
    office.teams.delete_organization(acting(&guest)).await?;
    assert_eq!(
        code(office.teams.delete_organization(acting(owner)).await),
        Some("ORGANIZATION_NOT_EMPTY")
    );
    Ok(())
}
