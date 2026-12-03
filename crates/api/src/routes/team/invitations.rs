use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use axum_extra::extract::CookieJar;
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::auth::session_response;
use super::super::{actor, limited};
use crate::dto::{
    AcceptInvitationRequest, CreatedInvitationDto, InvitationDto, InvitationLookupRequest,
    InvitationPreviewDto, InviteRequest, MeResponse, TotpChallengeDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::rate_limit::CredentialLimiter;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/invitations",
    tag = "team",
    description = "Lists invitations that were not accepted yet; requires the admin role",
    responses((status = 200, body = Vec<InvitationDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_invitations(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<InvitationDto>>> {
    let invitations = state.teams.invitations(&principal).await?;
    Ok(Json(invitations.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/invitations",
    tag = "team",
    description = "Invites an email address for three days and replaces an earlier invitation of the same address. The single-use token is returned only in this response; pass it on as a link to /invite#<token>. Requires the admin role",
    request_body = InviteRequest,
    responses(
        (status = 201, body = CreatedInvitationDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn invite(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<InviteRequest>,
) -> ApiResult<(StatusCode, Json<CreatedInvitationDto>)> {
    let (email, grant) = request.into_parts();
    let actor = actor(&principal, &client);
    let created = state.teams.invite(actor, &email, grant).await?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

#[utoipa::path(
    delete,
    path = "/api/v1/invitations/{id}",
    tag = "team",
    description = "Withdraws an invitation, so its link stops working; requires the admin role",
    params(("id" = Uuid, Path, description = "Invitation id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn withdraw_invitation(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .teams
        .withdraw_invitation(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/invitations/lookup",
    tag = "team",
    description = "Shows what an invitation token is for, without using it. Needs no session",
    request_body = InvitationLookupRequest,
    responses((status = 200, body = InvitationPreviewDto), (status = 404, body = ErrorEnvelope))
)]
pub async fn look_up_invitation(
    State(state): State<AppState>,
    Json(request): Json<InvitationLookupRequest>,
) -> ApiResult<Json<InvitationPreviewDto>> {
    let token = request.token.into_inner();
    Ok(Json(state.auth.preview_invitation(&token).await?.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/invitations/accept",
    tag = "team",
    description = "Joins the organization and signs in. A new address needs a name and a password to set; an existing account proves itself with its current password. Answers 202 with a challenge when that account uses two-factor sign-in",
    request_body = AcceptInvitationRequest,
    responses(
        (status = 200, body = MeResponse),
        (status = 202, body = TotpChallengeDto),
        (status = 401, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn accept_invitation(
    State(state): State<AppState>,
    client: ClientMeta,
    jar: CookieJar,
    Json(request): Json<AcceptInvitationRequest>,
) -> ApiResult<Response> {
    let outcome = state
        .auth
        .accept_invitation(request.into_input(client))
        .await?;
    Ok(session_response(&state, jar, outcome))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_invitations,
        invite,
        withdraw_invitation,
        look_up_invitation,
        accept_invitation
    ),
    components(schemas(
        InvitationDto,
        InviteRequest,
        CreatedInvitationDto,
        InvitationLookupRequest,
        InvitationPreviewDto,
        AcceptInvitationRequest
    ))
)]
pub(super) struct InvitationApi;

pub(super) fn invitation_routes(limiter: Option<&CredentialLimiter>) -> Router<AppState> {
    Router::new()
        .route("/invitations", get(list_invitations).post(invite))
        .route("/invitations/{id}", delete(withdraw_invitation))
        .route(
            "/invitations/lookup",
            limited(post(look_up_invitation), limiter),
        )
        .route(
            "/invitations/accept",
            limited(post(accept_invitation), limiter),
        )
}
