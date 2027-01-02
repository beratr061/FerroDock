use ferrodock_core::{AppError, AppResult, Id};
use time::{Duration, OffsetDateTime};
use zeroize::Zeroizing;

use super::access::ProjectAccess;
use super::model::{CurrentUser, Membership, Principal, Role};
use super::service::AuthService;

const CONFIRMATION_LIFETIME: Duration = Duration::minutes(5);

pub(super) fn is_recent(confirmed_at: Option<OffsetDateTime>, now: OffsetDateTime) -> bool {
    confirmed_at.is_some_and(|at| now - at < CONFIRMATION_LIFETIME)
}

pub(super) fn session_only() -> AppError {
    AppError::forbidden().with_param("reason", "SESSION_REQUIRED")
}

impl AuthService {
    pub(super) async fn membership(
        &self,
        user_id: Id,
        organization_id: Option<Id>,
    ) -> AppResult<Membership> {
        let mut memberships = self.memberships(user_id).await?.into_iter();
        let chosen = match organization_id {
            Some(id) => memberships.find(|m| m.organization_id == id),
            None => memberships.next(),
        };
        chosen.ok_or_else(|| AppError::unauthorized().with_param("reason", "NO_ORGANIZATION"))
    }

    pub(super) async fn project_access(
        &self,
        user_id: Id,
        membership: &Membership,
    ) -> AppResult<ProjectAccess> {
        if membership.all_projects || membership.role >= Role::Admin {
            return Ok(ProjectAccess::All);
        }
        self.repos
            .teams
            .member_projects(membership.organization_id, user_id)
            .await
            .map(ProjectAccess::Only)
    }

    pub async fn confirm_session(
        &self,
        principal: &Principal,
        password: Zeroizing<String>,
        ip_address: Option<&str>,
    ) -> AppResult<()> {
        let session_id = principal.session_id.ok_or_else(session_only)?;
        self.confirm_password(principal, password, ip_address)
            .await?;
        self.repos
            .sessions
            .confirm(session_id, OffsetDateTime::now_utc())
            .await
    }

    pub async fn switch_organization(
        &self,
        principal: &Principal,
        organization_id: Id,
    ) -> AppResult<CurrentUser> {
        let session_id = principal.session_id.ok_or_else(session_only)?;
        let membership = self
            .membership(principal.user_id, Some(organization_id))
            .await
            .map_err(|_| AppError::not_found("ORGANIZATION_NOT_FOUND"))?;
        self.repos
            .sessions
            .activate(session_id, membership.organization_id)
            .await?;
        self.load_current_user(principal.user_id, membership.organization_id)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirmation_lasts_five_minutes() {
        let now = OffsetDateTime::now_utc();
        assert!(is_recent(Some(now - Duration::minutes(4)), now));
        assert!(!is_recent(Some(now - Duration::minutes(5)), now));
        assert!(!is_recent(None, now));
    }
}
