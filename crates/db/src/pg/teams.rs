use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error, invitations, organizations};
use crate::TeamRepo;
use crate::records::OrganizationRecord;
use crate::teams::{
    InvitationRecord, MemberChange, MemberGrant, MemberRecord, NewInvitation, NewMember,
};

pub(super) type Tx<'a> = Transaction<'a, Postgres>;

#[async_trait]
impl TeamRepo for PgStore {
    async fn members(&self, organization_id: Id) -> AppResult<Vec<MemberRecord>> {
        let rows = sqlx::query!(
            r#"SELECT u.id, u.name, u.email, m.role, m.all_projects, m.created_at,
                 u.totp_enabled AS two_factor,
                 ARRAY(SELECT p.project_id FROM member_projects p
                       WHERE p.organization_id = m.organization_id AND p.user_id = m.user_id)
                   AS "project_ids!: Vec<Uuid>"
             FROM org_members m JOIN users u ON u.id = m.user_id
             WHERE m.organization_id = $1 ORDER BY m.created_at"#,
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| MemberRecord {
                user_id: row.id.into(),
                name: row.name,
                email: row.email,
                role: row.role,
                project_ids: limited(row.all_projects, row.project_ids),
                two_factor: row.two_factor,
                joined_at: row.created_at,
            })
            .collect())
    }

    async fn member_projects(&self, organization_id: Id, user_id: Id) -> AppResult<Vec<Id>> {
        sqlx::query_scalar!(
            "SELECT project_id FROM member_projects WHERE organization_id = $1 AND user_id = $2",
            organization_id.as_uuid(),
            user_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map(|ids| ids.into_iter().map(Id::from).collect())
        .map_err(db_error)
    }

    async fn change_member(
        &self,
        organization_id: Id,
        user_id: Id,
        grant: MemberGrant,
    ) -> AppResult<MemberChange> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let keeps_owner = grant.role == "owner";
        let allowed = check_owners(&mut tx, organization_id, user_id, keeps_owner).await?;
        if allowed != MemberChange::Done {
            return Ok(allowed);
        }
        sqlx::query!(
            "UPDATE org_members SET role = $3, all_projects = $4
             WHERE organization_id = $1 AND user_id = $2",
            organization_id.as_uuid(),
            user_id.as_uuid(),
            grant.role,
            grant.project_ids.is_none()
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        replace_projects(&mut tx, (organization_id, user_id), grant.project_ids).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(MemberChange::Done)
    }

    async fn remove_member(&self, organization_id: Id, user_id: Id) -> AppResult<MemberChange> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let allowed = check_owners(&mut tx, organization_id, user_id, false).await?;
        if allowed != MemberChange::Done {
            return Ok(allowed);
        }
        let (organization, user) = (organization_id.as_uuid(), user_id.as_uuid());
        sqlx::query!(
            "DELETE FROM org_members WHERE organization_id = $1 AND user_id = $2",
            organization,
            user
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "UPDATE api_keys SET revoked_at = now()
             WHERE organization_id = $1 AND user_id = $2 AND revoked_at IS NULL",
            organization,
            user
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "UPDATE sessions SET active_organization_id = NULL
             WHERE active_organization_id = $1 AND user_id = $2",
            organization,
            user
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(MemberChange::Done)
    }

    async fn project_of(&self, resource_id: Id) -> AppResult<Option<Id>> {
        organizations::project_of(&self.pool, resource_id).await
    }

    async fn owns_panel(&self, organization_id: Id) -> AppResult<bool> {
        organizations::owns_panel(&self.pool, organization_id).await
    }

    async fn create_organization(
        &self,
        organization: OrganizationRecord,
        owner_id: Id,
    ) -> AppResult<()> {
        organizations::create(&self.pool, organization, owner_id).await
    }

    async fn rename_organization(&self, id: Id, name: &str) -> AppResult<()> {
        organizations::rename(&self.pool, id, name).await
    }

    async fn delete_empty_organization(&self, id: Id) -> AppResult<bool> {
        organizations::delete_empty(&self.pool, id).await
    }

    async fn invite(&self, invitation: NewInvitation) -> AppResult<()> {
        invitations::create(&self.pool, invitation).await
    }

    async fn invitations(&self, organization_id: Id) -> AppResult<Vec<InvitationRecord>> {
        invitations::list(&self.pool, organization_id).await
    }

    async fn find_invitation(
        &self,
        token_hash: &[u8],
        now: OffsetDateTime,
    ) -> AppResult<Option<InvitationRecord>> {
        invitations::find(&self.pool, token_hash, now).await
    }

    async fn withdraw_invitation(&self, organization_id: Id, id: Id) -> AppResult<bool> {
        invitations::withdraw(&self.pool, organization_id, id).await
    }

    async fn accept_invitation(
        &self,
        id: Id,
        user_id: Id,
        new_member: Option<NewMember>,
    ) -> AppResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let accepted = invitations::accept(&mut tx, id, user_id, new_member).await?;
        if accepted {
            tx.commit().await.map_err(db_error)?;
        }
        Ok(accepted)
    }
}

pub(super) fn limited(all_projects: bool, ids: Vec<Uuid>) -> Option<Vec<Id>> {
    (!all_projects).then(|| ids.into_iter().map(Id::from).collect())
}

async fn check_owners(
    tx: &mut Tx<'_>,
    organization_id: Id,
    user_id: Id,
    keeps_owner: bool,
) -> AppResult<MemberChange> {
    let members = sqlx::query!(
        "SELECT user_id, role FROM org_members WHERE organization_id = $1 FOR UPDATE",
        organization_id.as_uuid()
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    if !members.iter().any(|m| m.user_id == user_id.as_uuid()) {
        return Ok(MemberChange::NotFound);
    }
    let other_owner = members
        .iter()
        .any(|m| m.role == "owner" && m.user_id != user_id.as_uuid());
    Ok(if keeps_owner || other_owner {
        MemberChange::Done
    } else {
        MemberChange::LastOwner
    })
}

pub(super) async fn replace_projects(
    tx: &mut Tx<'_>,
    (organization_id, user_id): (Id, Id),
    project_ids: Option<Vec<Id>>,
) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM member_projects WHERE organization_id = $1 AND user_id = $2",
        organization_id.as_uuid(),
        user_id.as_uuid()
    )
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    let ids: Vec<Uuid> = project_ids.iter().flatten().map(Id::as_uuid).collect();
    sqlx::query!(
        "INSERT INTO member_projects (organization_id, user_id, project_id)
         SELECT $1, $2, id FROM projects WHERE organization_id = $1 AND id = ANY($3)",
        organization_id.as_uuid(),
        user_id.as_uuid(),
        &ids
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}
