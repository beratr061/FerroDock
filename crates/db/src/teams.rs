use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::records::{OrganizationRecord, UserRecord};

#[derive(Debug, Clone)]
pub struct MemberRecord {
    pub user_id: Id,
    pub name: String,
    pub email: String,
    pub role: String,
    pub project_ids: Option<Vec<Id>>,
    pub two_factor: bool,
    pub joined_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct MemberGrant {
    pub role: String,
    pub project_ids: Option<Vec<Id>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberChange {
    Done,
    NotFound,
    LastOwner,
}

#[derive(Debug)]
pub struct NewInvitation {
    pub id: Id,
    pub organization_id: Id,
    pub email: String,
    pub email_normalized: String,
    pub grant: MemberGrant,
    pub token_hash: Vec<u8>,
    pub invited_by: Id,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct InvitationRecord {
    pub id: Id,
    pub organization_id: Id,
    pub organization_name: String,
    pub email: String,
    pub email_normalized: String,
    pub grant: MemberGrant,
    pub invited_by: Option<String>,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug)]
pub struct NewMember {
    pub user: UserRecord,
    pub email_normalized: String,
}

#[async_trait]
pub trait TeamRepo: Send + Sync + 'static {
    async fn members(&self, organization_id: Id) -> AppResult<Vec<MemberRecord>>;
    async fn member_projects(&self, organization_id: Id, user_id: Id) -> AppResult<Vec<Id>>;
    async fn change_member(
        &self,
        organization_id: Id,
        user_id: Id,
        grant: MemberGrant,
    ) -> AppResult<MemberChange>;
    async fn remove_member(&self, organization_id: Id, user_id: Id) -> AppResult<MemberChange>;
    async fn project_of(&self, resource_id: Id) -> AppResult<Option<Id>>;
    async fn owns_panel(&self, organization_id: Id) -> AppResult<bool>;
    async fn create_organization(
        &self,
        organization: OrganizationRecord,
        owner_id: Id,
    ) -> AppResult<()>;
    async fn rename_organization(&self, id: Id, name: &str) -> AppResult<()>;
    async fn delete_empty_organization(&self, id: Id) -> AppResult<bool>;
    async fn invite(&self, invitation: NewInvitation) -> AppResult<()>;
    async fn invitations(&self, organization_id: Id) -> AppResult<Vec<InvitationRecord>>;
    async fn find_invitation(
        &self,
        token_hash: &[u8],
        now: OffsetDateTime,
    ) -> AppResult<Option<InvitationRecord>>;
    async fn withdraw_invitation(&self, organization_id: Id, id: Id) -> AppResult<bool>;
    async fn accept_invitation(
        &self,
        id: Id,
        user_id: Id,
        new_member: Option<NewMember>,
    ) -> AppResult<bool>;
}
