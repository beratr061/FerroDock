use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::accounts::{NewEmail, OpenSessionRecord};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use super::grants::session_only;
use super::input::normalize_email;
use super::model::{CurrentUser, Principal};
use super::service::{AuditContext, AuthService};
use super::{password, tokens};
use crate::text::clean_name;

#[derive(Debug)]
pub struct OpenSession {
    pub record: OpenSessionRecord,
    pub current: bool,
}

pub struct PasswordChange {
    pub current: Zeroizing<String>,
    pub new: Zeroizing<String>,
}

impl std::fmt::Debug for PasswordChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordChange(***)")
    }
}

fn email_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("EMAIL_IN_USE")
    } else {
        error
    }
}

impl AuthService {
    pub async fn rename_account(
        &self,
        principal: &Principal,
        name: &str,
        ip_address: Option<&str>,
    ) -> AppResult<CurrentUser> {
        principal.session_id.ok_or_else(session_only)?;
        let name = clean_name(name, "NAME_INVALID")?;
        self.repos.accounts.rename(principal.user_id, &name).await?;
        self.audit_account(principal, ip_address, "auth.name_changed")
            .await;
        self.current_user(principal).await
    }

    pub async fn change_email(
        &self,
        principal: &Principal,
        (email, password): (&str, Zeroizing<String>),
        ip_address: Option<&str>,
    ) -> AppResult<CurrentUser> {
        principal.session_id.ok_or_else(session_only)?;
        let email = NewEmail {
            email_normalized: normalize_email(email)?,
            email: email.trim().to_owned(),
        };
        self.confirm_password(principal, password, ip_address)
            .await?;
        self.repos
            .accounts
            .change_email(principal.user_id, email)
            .await
            .map_err(email_taken)?;
        self.audit_account(principal, ip_address, "auth.email_changed")
            .await;
        self.current_user(principal).await
    }

    pub async fn change_password(
        &self,
        principal: &Principal,
        change: PasswordChange,
        ip_address: Option<&str>,
    ) -> AppResult<()> {
        let session_id = principal.session_id.ok_or_else(session_only)?;
        password::validate_strength(&change.new)?;
        self.confirm_password(principal, change.current, ip_address)
            .await?;
        let hash = password::hash(change.new).await?;
        self.repos
            .accounts
            .replace_password(principal.user_id, &hash, Some(session_id))
            .await?;
        self.audit_account(principal, ip_address, "auth.password_changed")
            .await;
        Ok(())
    }

    pub async fn open_sessions(&self, principal: &Principal) -> AppResult<Vec<OpenSession>> {
        let session_id = principal.session_id.ok_or_else(session_only)?;
        let now = OffsetDateTime::now_utc();
        let records = self.repos.accounts.open_sessions(principal.user_id, now);
        Ok(records
            .await?
            .into_iter()
            .map(|record| OpenSession {
                current: record.id == session_id,
                record,
            })
            .collect())
    }

    pub async fn end_session(
        &self,
        principal: &Principal,
        id: Id,
        ip_address: Option<&str>,
    ) -> AppResult<()> {
        principal.session_id.ok_or_else(session_only)?;
        if !self
            .repos
            .accounts
            .end_session(principal.user_id, id)
            .await?
        {
            return Err(AppError::not_found("SESSION_NOT_FOUND"));
        }
        self.audit_account(principal, ip_address, "auth.session_ended")
            .await;
        Ok(())
    }

    pub async fn end_other_sessions(
        &self,
        principal: &Principal,
        ip_address: Option<&str>,
    ) -> AppResult<()> {
        let session_id = principal.session_id.ok_or_else(session_only)?;
        self.repos
            .accounts
            .end_other_sessions(principal.user_id, session_id)
            .await?;
        self.audit_account(principal, ip_address, "auth.sessions_ended")
            .await;
        Ok(())
    }

    pub async fn reset_password(
        &self,
        email: &str,
        disable_two_factor: bool,
    ) -> AppResult<Zeroizing<String>> {
        let user = self
            .repos
            .identity
            .find_user_by_email(&normalize_email(email)?)
            .await?
            .ok_or_else(|| AppError::not_found("USER_NOT_FOUND"))?;
        let password = tokens::new_password();
        let hash = password::hash(password.clone()).await?;
        self.repos
            .accounts
            .replace_password(user.id, &hash, None)
            .await?;
        if disable_two_factor {
            self.repos.identity.set_totp_secret(user.id, None).await?;
        }
        let memberships = self.memberships(user.id).await?;
        let context = AuditContext {
            organization_id: memberships.first().map(|m| m.organization_id),
            actor_id: None,
            ip_address: None,
        };
        self.audit(&context, "auth.password_reset", "user", Some(user.id))
            .await;
        Ok(password)
    }

    pub(super) async fn audit_account(
        &self,
        principal: &Principal,
        ip_address: Option<&str>,
        action: &'static str,
    ) {
        let context = AuditContext {
            organization_id: Some(principal.organization_id),
            actor_id: Some(principal.user_id),
            ip_address,
        };
        self.audit(&context, action, "user", Some(principal.user_id))
            .await;
    }
}
