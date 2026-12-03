use std::str::FromStr;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::teams::{InvitationRecord, MemberGrant, MemberRecord};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use crate::auth::Role;

const MAX_PROJECTS: usize = 500;

#[derive(Debug, Clone)]
pub struct GrantInput {
    pub role: Role,
    pub project_ids: Option<Vec<Id>>,
}

impl GrantInput {
    pub(super) fn checked(self) -> AppResult<MemberGrant> {
        let project_ids = self.project_ids.filter(|_| self.role < Role::Admin);
        if project_ids
            .as_ref()
            .is_some_and(|ids| ids.len() > MAX_PROJECTS)
        {
            return Err(AppError::validation("MEMBER_PROJECTS_TOO_MANY"));
        }
        Ok(MemberGrant {
            role: self.role.as_str().to_owned(),
            project_ids,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Member {
    pub user_id: Id,
    pub name: String,
    pub email: String,
    pub role: Role,
    pub project_ids: Option<Vec<Id>>,
    pub two_factor: bool,
    pub joined_at: OffsetDateTime,
}

impl TryFrom<MemberRecord> for Member {
    type Error = AppError;

    fn try_from(record: MemberRecord) -> AppResult<Self> {
        Ok(Self {
            user_id: record.user_id,
            name: record.name,
            email: record.email,
            role: Role::from_str(&record.role)?,
            project_ids: record.project_ids,
            two_factor: record.two_factor,
            joined_at: record.joined_at,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Invitation {
    pub id: Id,
    pub email: String,
    pub role: Role,
    pub project_ids: Option<Vec<Id>>,
    pub invited_by: Option<String>,
    pub expires_at: OffsetDateTime,
}

impl TryFrom<InvitationRecord> for Invitation {
    type Error = AppError;

    fn try_from(record: InvitationRecord) -> AppResult<Self> {
        Ok(Self {
            id: record.id,
            email: record.email,
            role: Role::from_str(&record.grant.role)?,
            project_ids: record.grant.project_ids,
            invited_by: record.invited_by,
            expires_at: record.expires_at,
        })
    }
}

#[derive(Debug)]
pub struct CreatedInvitation {
    pub token: Zeroizing<String>,
    pub expires_at: OffsetDateTime,
}
