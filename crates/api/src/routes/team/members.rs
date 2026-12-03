use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{MemberDto, MemberRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/members",
    tag = "team",
    description = "Lists the members of the active organization. project_ids is null when a member can reach every project",
    responses((status = 200, body = Vec<MemberDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_members(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<MemberDto>>> {
    let members = state.teams.members(&principal).await?;
    Ok(Json(members.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    patch,
    path = "/api/v1/members/{id}",
    tag = "team",
    description = "Sets a member's role and, for developers and viewers, the projects they can reach. Nobody can hand out or change a role above their own, and the last owner stays. Requires the admin role",
    params(("id" = Uuid, Path, description = "User id")),
    request_body = MemberRequest,
    responses(
        (status = 200, body = MemberDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn change_member(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<MemberRequest>,
) -> ApiResult<Json<MemberDto>> {
    let actor = actor(&principal, &client);
    let member = state
        .teams
        .change_member(actor, id.into(), request.into())
        .await?;
    Ok(Json(member.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/members/{id}",
    tag = "team",
    description = "Removes a member and revokes their API keys for this organization; your own id leaves the organization. Removing others requires the admin role",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn remove_member(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .teams
        .remove_member(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(list_members, change_member, remove_member),
    components(schemas(MemberDto, MemberRequest))
)]
pub(super) struct MemberApi;

pub(super) fn member_routes() -> Router<AppState> {
    Router::new()
        .route("/members", get(list_members))
        .route("/members/{id}", patch(change_member).delete(remove_member))
}
