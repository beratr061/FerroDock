use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{RegistryDto, RegistryRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/registries",
    tag = "registries",
    description = "Lists the registry accounts used to pull private images; passwords are never returned. Requires the admin role",
    responses((status = 200, body = Vec<RegistryDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_registries(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<RegistryDto>>> {
    let registries = state.registries.list(&principal).await?;
    Ok(Json(registries.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/registries",
    tag = "registries",
    description = "Adds the account for a registry after signing in with it, from the panel server or from the given server. An organization keeps one account per registry",
    request_body = RegistryRequest,
    responses(
        (status = 201, body = RegistryDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_registry(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<RegistryRequest>,
) -> ApiResult<(StatusCode, Json<RegistryDto>)> {
    let registry = state
        .registries
        .create(actor(&principal, &client), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(registry.into())))
}

#[utoipa::path(
    put,
    path = "/api/v1/registries/{id}",
    tag = "registries",
    description = "Replaces an account after signing in with it. Leaving the password out keeps the stored one, unless the registry address changes",
    params(("id" = Uuid, Path, description = "Registry account id")),
    request_body = RegistryRequest,
    responses(
        (status = 200, body = RegistryDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn update_registry(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<RegistryRequest>,
) -> ApiResult<Json<RegistryDto>> {
    let registry = state
        .registries
        .update(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(registry.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/registries/{id}",
    tag = "registries",
    description = "Removes an account; running containers are not affected. Requires the admin role",
    params(("id" = Uuid, Path, description = "Registry account id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn delete_registry(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .registries
        .delete(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/registries/{id}/test",
    tag = "registries",
    description = "Checks that the registry still accepts the stored account; requires the admin role",
    params(("id" = Uuid, Path, description = "Registry account id")),
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn test_registry(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state.registries.check(&principal, id.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_registries,
        create_registry,
        update_registry,
        delete_registry,
        test_registry
    ),
    components(schemas(RegistryDto, RegistryRequest))
)]
pub(crate) struct RegistryApi;

pub(crate) fn registry_routes() -> Router<AppState> {
    Router::new()
        .route("/registries", get(list_registries).post(create_registry))
        .route(
            "/registries/{id}",
            put(update_registry).delete(delete_registry),
        )
        .route("/registries/{id}/test", post(test_registry))
}
