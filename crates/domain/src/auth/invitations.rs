use std::str::FromStr;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::records::UserRecord;
use ferrodock_db::teams::{InvitationRecord, NewMember};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use super::challenge::SignInOutcome;
use super::input::{SignInInput, clean_locale};
use super::model::Role;
use super::service::{AuditContext, AuthService};
use super::{password, tokens};
use crate::text::clean_name;

#[derive(Debug)]
pub struct InvitationPreview {
    pub organization_name: String,
    pub email: String,
    pub role: Role,
    pub invited_by: Option<String>,
    pub account_exists: bool,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug)]
pub struct AcceptInput {
    pub token: Zeroizing<String>,
    pub name: Option<String>,
    pub password: Zeroizing<String>,
    pub locale: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

fn unusable() -> AppError {
    AppError::not_found("INVITATION_NOT_FOUND")
}

impl AuthService {
    async fn invitation(&self, token: &str) -> AppResult<InvitationRecord> {
        self.repos
            .teams
            .find_invitation(&tokens::digest(token), OffsetDateTime::now_utc())
            .await?
            .ok_or_else(unusable)
    }

    pub async fn preview_invitation(&self, token: &str) -> AppResult<InvitationPreview> {
        let invitation = self.invitation(token).await?;
        let account = self
            .repos
            .identity
            .find_user_by_email(&invitation.email_normalized)
            .await?;
        Ok(InvitationPreview {
            role: Role::from_str(&invitation.grant.role)?,
            organization_name: invitation.organization_name,
            email: invitation.email,
            invited_by: invitation.invited_by,
            account_exists: account.is_some(),
            expires_at: invitation.expires_at,
        })
    }

    pub async fn accept_invitation(&self, input: AcceptInput) -> AppResult<SignInOutcome> {
        let invitation = self.invitation(&input.token).await?;
        let account = self
            .repos
            .identity
            .find_user_by_email(&invitation.email_normalized)
            .await?;
        let client = (input.ip_address.clone(), input.user_agent.clone());
        let user_id = match account {
            Some(_) => self.join_existing(&invitation, input).await?,
            None => self.join_new(&invitation, input).await?,
        };
        let context = AuditContext {
            organization_id: Some(invitation.organization_id),
            actor_id: Some(user_id),
            ip_address: client.0.as_deref(),
        };
        self.audit(&context, "member.joined", "member", Some(user_id))
            .await;
        self.open_session(user_id, invitation.organization_id, client)
            .await
    }

    async fn join_existing(
        &self,
        invitation: &InvitationRecord,
        input: AcceptInput,
    ) -> AppResult<Id> {
        let credentials = SignInInput {
            email: invitation.email_normalized.clone(),
            password: input.password,
            ip_address: input.ip_address,
            user_agent: input.user_agent,
        };
        let user = self.verify_credentials(&credentials).await?;
        self.take_invitation(invitation.id, user.id, None).await?;
        Ok(user.id)
    }

    async fn join_new(&self, invitation: &InvitationRecord, input: AcceptInput) -> AppResult<Id> {
        password::validate_strength(&input.password)?;
        let user = UserRecord {
            id: Id::new(),
            email: invitation.email.clone(),
            name: clean_name(input.name.as_deref().unwrap_or_default(), "NAME_INVALID")?,
            password_hash: password::hash(input.password).await?,
            locale: clean_locale(&input.locale),
            theme: "system".to_owned(),
        };
        let user_id = user.id;
        let member = NewMember {
            user,
            email_normalized: invitation.email_normalized.clone(),
        };
        self.take_invitation(invitation.id, user_id, Some(member))
            .await?;
        Ok(user_id)
    }

    async fn take_invitation(
        &self,
        id: Id,
        user_id: Id,
        new_member: Option<NewMember>,
    ) -> AppResult<()> {
        let taken = self
            .repos
            .teams
            .accept_invitation(id, user_id, new_member)
            .await?;
        if taken { Ok(()) } else { Err(unusable()) }
    }
}
