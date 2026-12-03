use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::db_error;
use super::teams::{Tx, limited, replace_projects};
use crate::teams::{InvitationRecord, MemberGrant, NewInvitation, NewMember};

struct InvitationRow {
    id: Uuid,
    organization_id: Uuid,
    organization_name: String,
    email: String,
    email_normalized: String,
    role: String,
    all_projects: bool,
    project_ids: Vec<Uuid>,
    inviter: Option<String>,
    expires_at: OffsetDateTime,
}

impl From<InvitationRow> for InvitationRecord {
    fn from(row: InvitationRow) -> Self {
        Self {
            id: row.id.into(),
            organization_id: row.organization_id.into(),
            organization_name: row.organization_name,
            email: row.email,
            email_normalized: row.email_normalized,
            grant: MemberGrant {
                role: row.role,
                project_ids: limited(row.all_projects, row.project_ids),
            },
            invited_by: row.inviter,
            expires_at: row.expires_at,
        }
    }
}

pub(super) async fn create(pool: &PgPool, invitation: NewInvitation) -> AppResult<()> {
    let grant = invitation.grant;
    let project_ids: Vec<Uuid> = grant
        .project_ids
        .iter()
        .flatten()
        .map(Id::as_uuid)
        .collect();
    sqlx::query!(
        "INSERT INTO invitations (id, organization_id, email, email_normalized, role,
             all_projects, project_ids, token_hash, invited_by, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (organization_id, email_normalized) DO UPDATE SET
             id = excluded.id, email = excluded.email, role = excluded.role,
             all_projects = excluded.all_projects, project_ids = excluded.project_ids,
             token_hash = excluded.token_hash, invited_by = excluded.invited_by,
             expires_at = excluded.expires_at, created_at = now()",
        invitation.id.as_uuid(),
        invitation.organization_id.as_uuid(),
        invitation.email,
        invitation.email_normalized,
        grant.role,
        grant.project_ids.is_none(),
        &project_ids,
        invitation.token_hash,
        invitation.invited_by.as_uuid(),
        invitation.expires_at
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn list(pool: &PgPool, organization_id: Id) -> AppResult<Vec<InvitationRecord>> {
    sqlx::query_as!(
        InvitationRow,
        r#"SELECT i.id, i.organization_id, o.name AS organization_name, i.email,
             i.email_normalized, i.role, i.all_projects, i.project_ids,
             u.name AS "inviter?", i.expires_at
         FROM invitations i JOIN organizations o ON o.id = i.organization_id
         LEFT JOIN users u ON u.id = i.invited_by
         WHERE i.organization_id = $1 ORDER BY i.created_at DESC"#,
        organization_id.as_uuid()
    )
    .fetch_all(pool)
    .await
    .map(|rows| rows.into_iter().map(InvitationRecord::from).collect())
    .map_err(db_error)
}

pub(super) async fn find(
    pool: &PgPool,
    token_hash: &[u8],
    now: OffsetDateTime,
) -> AppResult<Option<InvitationRecord>> {
    sqlx::query_as!(
        InvitationRow,
        r#"SELECT i.id, i.organization_id, o.name AS organization_name, i.email,
             i.email_normalized, i.role, i.all_projects, i.project_ids,
             u.name AS "inviter?", i.expires_at
         FROM invitations i JOIN organizations o ON o.id = i.organization_id
         LEFT JOIN users u ON u.id = i.invited_by
         WHERE i.token_hash = $1 AND i.expires_at > $2"#,
        token_hash,
        now
    )
    .fetch_optional(pool)
    .await
    .map(|row| row.map(InvitationRecord::from))
    .map_err(db_error)
}

pub(super) async fn withdraw(pool: &PgPool, organization_id: Id, id: Id) -> AppResult<bool> {
    sqlx::query!(
        "DELETE FROM invitations WHERE organization_id = $1 AND id = $2",
        organization_id.as_uuid(),
        id.as_uuid()
    )
    .execute(pool)
    .await
    .map(|result| result.rows_affected() > 0)
    .map_err(db_error)
}

async fn insert_user(tx: &mut Tx<'_>, member: NewMember) -> AppResult<()> {
    let user = member.user;
    sqlx::query!(
        "INSERT INTO users (id, email, email_normalized, name, password_hash, locale)
         VALUES ($1, $2, $3, $4, $5, $6)",
        user.id.as_uuid(),
        user.email,
        member.email_normalized,
        user.name,
        user.password_hash,
        user.locale
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn accept(
    tx: &mut Tx<'_>,
    id: Id,
    user_id: Id,
    new_member: Option<NewMember>,
) -> AppResult<bool> {
    let taken = sqlx::query!(
        "DELETE FROM invitations WHERE id = $1 AND expires_at > now()
         RETURNING organization_id, role, all_projects, project_ids",
        id.as_uuid()
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let Some(invitation) = taken else {
        return Ok(false);
    };
    if let Some(member) = new_member {
        insert_user(tx, member).await?;
    }
    let joined = sqlx::query!(
        "INSERT INTO org_members (organization_id, user_id, role, all_projects)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        invitation.organization_id,
        user_id.as_uuid(),
        invitation.role,
        invitation.all_projects
    )
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    if joined.rows_affected() > 0 {
        let projects = limited(invitation.all_projects, invitation.project_ids);
        let member = (invitation.organization_id.into(), user_id);
        replace_projects(tx, member, projects).await?;
    }
    Ok(true)
}
