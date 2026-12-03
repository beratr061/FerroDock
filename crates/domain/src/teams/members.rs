use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::TeamRepo;
use ferrodock_db::teams::{MemberChange, NewInvitation};
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};

use super::model::{CreatedInvitation, GrantInput, Invitation, Member};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role, normalize_email, tokens};

const INVITATION_LIFETIME: Duration = Duration::days(3);

#[derive(Clone)]
pub struct TeamService {
    pub(super) repo: Arc<dyn TeamRepo>,
    pub(super) audit: AuditLog,
}

impl std::fmt::Debug for TeamService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TeamService")
    }
}

fn require_at_least(principal: &Principal, role: Role) -> AppResult<()> {
    if role > principal.role {
        return Err(AppError::forbidden().with_param("reason", "ROLE_EXCEEDS_MEMBERSHIP"));
    }
    Ok(())
}

fn settle(change: MemberChange) -> AppResult<()> {
    match change {
        MemberChange::Done => Ok(()),
        MemberChange::NotFound => Err(AppError::not_found("MEMBER_NOT_FOUND")),
        MemberChange::LastOwner => Err(AppError::conflict("LAST_OWNER")),
    }
}

impl TeamService {
    pub fn new(repo: Arc<dyn TeamRepo>, audit: AuditLog) -> Self {
        Self { repo, audit }
    }

    pub async fn members(&self, principal: &Principal) -> AppResult<Vec<Member>> {
        self.repo
            .members(principal.organization_id)
            .await?
            .into_iter()
            .map(Member::try_from)
            .collect()
    }

    async fn member(&self, principal: &Principal, user_id: Id) -> AppResult<Member> {
        self.members(principal)
            .await?
            .into_iter()
            .find(|member| member.user_id == user_id)
            .ok_or_else(|| AppError::not_found("MEMBER_NOT_FOUND"))
    }

    pub async fn change_member(
        &self,
        actor: Actor<'_>,
        user_id: Id,
        input: GrantInput,
    ) -> AppResult<Member> {
        actor.principal.require(Role::Admin)?;
        let current = self.member(actor.principal, user_id).await?;
        require_at_least(actor.principal, current.role.max(input.role))?;
        let metadata = json!({ "from": current.role, "to": input.role });
        let change = self
            .repo
            .change_member(actor.principal.organization_id, user_id, input.checked()?)
            .await?;
        settle(change)?;
        self.audit
            .change(actor, "member.updated", user_id, metadata)
            .await;
        self.member(actor.principal, user_id).await
    }

    pub async fn remove_member(&self, actor: Actor<'_>, user_id: Id) -> AppResult<()> {
        let leaving = actor.principal.user_id == user_id;
        if !leaving {
            actor.principal.require(Role::Admin)?;
            let current = self.member(actor.principal, user_id).await?;
            require_at_least(actor.principal, current.role)?;
        }
        let organization_id = actor.principal.organization_id;
        settle(self.repo.remove_member(organization_id, user_id).await?)?;
        let metadata = json!({ "left": leaving });
        self.audit
            .change(actor, "member.removed", user_id, metadata)
            .await;
        Ok(())
    }

    pub async fn invitations(&self, principal: &Principal) -> AppResult<Vec<Invitation>> {
        principal.require(Role::Admin)?;
        self.repo
            .invitations(principal.organization_id)
            .await?
            .into_iter()
            .map(Invitation::try_from)
            .collect()
    }

    pub async fn invite(
        &self,
        actor: Actor<'_>,
        email: &str,
        input: GrantInput,
    ) -> AppResult<CreatedInvitation> {
        actor.principal.require(Role::Admin)?;
        require_at_least(actor.principal, input.role)?;
        let email_normalized = normalize_email(email)?;
        let members = self.members(actor.principal).await?;
        if members
            .iter()
            .any(|member| member.email.trim().to_lowercase() == email_normalized)
        {
            return Err(AppError::conflict("ALREADY_A_MEMBER"));
        }
        let token = tokens::new_session_token();
        let expires_at = OffsetDateTime::now_utc() + INVITATION_LIFETIME;
        let id = Id::new();
        let metadata = json!({ "email": email_normalized, "role": input.role });
        let invitation = NewInvitation {
            id,
            organization_id: actor.principal.organization_id,
            email: email.trim().to_owned(),
            email_normalized,
            grant: input.checked()?,
            token_hash: tokens::digest(&token),
            invited_by: actor.principal.user_id,
            expires_at,
        };
        self.repo.invite(invitation).await?;
        self.audit
            .change(actor, "invitation.created", id, metadata)
            .await;
        Ok(CreatedInvitation { token, expires_at })
    }

    pub async fn withdraw_invitation(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Admin)?;
        let organization_id = actor.principal.organization_id;
        if !self.repo.withdraw_invitation(organization_id, id).await? {
            return Err(AppError::not_found("INVITATION_NOT_FOUND"));
        }
        self.audit
            .change(actor, "invitation.deleted", id, Value::Null)
            .await;
        Ok(())
    }
}
