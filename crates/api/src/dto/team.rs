use ferrodock_domain::auth::{AcceptInput, InvitationPreview};
use ferrodock_domain::teams::{CreatedInvitation, GrantInput, Invitation, Member};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{Password, RoleDto};
use crate::extract::ClientMeta;

fn ids(project_ids: Option<Vec<ferrodock_core::Id>>) -> Option<Vec<Uuid>> {
    project_ids.map(|ids| ids.iter().map(ferrodock_core::Id::as_uuid).collect())
}

fn grant(role: RoleDto, project_ids: Option<Vec<Uuid>>) -> GrantInput {
    GrantInput {
        role: role.into(),
        project_ids: project_ids.map(|ids| ids.into_iter().map(Into::into).collect()),
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MemberRequest {
    pub role: RoleDto,
    pub project_ids: Option<Vec<Uuid>>,
}

impl From<MemberRequest> for GrantInput {
    fn from(request: MemberRequest) -> Self {
        grant(request.role, request.project_ids)
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InviteRequest {
    pub email: String,
    pub role: RoleDto,
    pub project_ids: Option<Vec<Uuid>>,
}

impl InviteRequest {
    pub fn into_parts(self) -> (String, GrantInput) {
        (self.email, grant(self.role, self.project_ids))
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MemberDto {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: RoleDto,
    pub project_ids: Option<Vec<Uuid>>,
    pub two_factor: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub joined_at: OffsetDateTime,
}

impl From<Member> for MemberDto {
    fn from(member: Member) -> Self {
        Self {
            user_id: member.user_id.as_uuid(),
            name: member.name,
            email: member.email,
            role: member.role.into(),
            project_ids: ids(member.project_ids),
            two_factor: member.two_factor,
            joined_at: member.joined_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvitationDto {
    pub id: Uuid,
    pub email: String,
    pub role: RoleDto,
    pub project_ids: Option<Vec<Uuid>>,
    pub invited_by: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: OffsetDateTime,
}

impl From<Invitation> for InvitationDto {
    fn from(invitation: Invitation) -> Self {
        Self {
            id: invitation.id.as_uuid(),
            email: invitation.email,
            role: invitation.role.into(),
            project_ids: ids(invitation.project_ids),
            invited_by: invitation.invited_by,
            expires_at: invitation.expires_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreatedInvitationDto {
    pub token: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: OffsetDateTime,
}

impl From<CreatedInvitation> for CreatedInvitationDto {
    fn from(created: CreatedInvitation) -> Self {
        Self {
            token: created.token.to_string(),
            expires_at: created.expires_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InvitationLookupRequest {
    #[schema(value_type = String, format = Password)]
    pub token: Password,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InvitationPreviewDto {
    pub organization_name: String,
    pub email: String,
    pub role: RoleDto,
    pub invited_by: Option<String>,
    pub account_exists: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: OffsetDateTime,
}

impl From<InvitationPreview> for InvitationPreviewDto {
    fn from(preview: InvitationPreview) -> Self {
        Self {
            organization_name: preview.organization_name,
            email: preview.email,
            role: preview.role.into(),
            invited_by: preview.invited_by,
            account_exists: preview.account_exists,
            expires_at: preview.expires_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AcceptInvitationRequest {
    #[schema(value_type = String, format = Password)]
    pub token: Password,
    pub name: Option<String>,
    #[schema(value_type = String, format = Password)]
    pub password: Password,
    pub locale: Option<String>,
}

impl AcceptInvitationRequest {
    pub fn into_input(self, client: ClientMeta) -> AcceptInput {
        AcceptInput {
            token: self.token.into_inner(),
            name: self.name,
            password: self.password.into_inner(),
            locale: self.locale.unwrap_or_default(),
            ip_address: client.ip_address,
            user_agent: client.user_agent,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OrganizationRequest {
    pub name: String,
}
