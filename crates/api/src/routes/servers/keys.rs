use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{SshKeyDto, SshKeyRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/ssh-keys",
    tag = "servers",
    description = "Lists the SSH keys used to reach servers; private keys are never returned. Requires the owner role",
    responses((status = 200, body = Vec<SshKeyDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_ssh_keys(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<SshKeyDto>>> {
    let keys = state.servers.ssh_keys(&principal).await?;
    Ok(Json(keys.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/ssh-keys",
    tag = "servers",
    description = "Creates an Ed25519 key pair, or imports an Ed25519 or ECDSA private key when private_key is given",
    request_body = SshKeyRequest,
    responses(
        (status = 201, body = SshKeyDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_ssh_key(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<SshKeyRequest>,
) -> ApiResult<(StatusCode, Json<SshKeyDto>)> {
    let key = state
        .servers
        .add_ssh_key(actor(&principal, &client), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(key.into())))
}

#[utoipa::path(
    delete,
    path = "/api/v1/ssh-keys/{id}",
    tag = "servers",
    description = "Deletes a key that no server uses",
    params(("id" = Uuid, Path, description = "Key id")),
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn delete_ssh_key(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .servers
        .delete_ssh_key(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(list_ssh_keys, create_ssh_key, delete_ssh_key),
    components(schemas(SshKeyDto, SshKeyRequest))
)]
pub(super) struct SshKeyApi;

pub(super) fn ssh_key_routes() -> Router<AppState> {
    Router::new()
        .route("/ssh-keys", get(list_ssh_keys).post(create_ssh_key))
        .route("/ssh-keys/{id}", delete(delete_ssh_key))
}
