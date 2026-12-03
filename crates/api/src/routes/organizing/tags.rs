use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::dto::{TagDeploymentDto, TagDto, TagsRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::routes::actor;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/tags",
    tag = "applications",
    description = "Lists the tags in use with the applications you can reach",
    responses((status = 200, body = Vec<TagDto>), (status = 401, body = ErrorEnvelope))
)]
pub async fn list_tags(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<TagDto>>> {
    let tags = state.organizing.tags(&principal).await?;
    Ok(Json(tags.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/tags",
    tag = "applications",
    description = "Replaces the tags of an application; requires the developer role",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = TagsRequest,
    responses(
        (status = 200, body = Vec<String>),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_tags(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<TagsRequest>,
) -> ApiResult<Json<Vec<String>>> {
    let tags = state
        .organizing
        .set_tags(actor(&principal, &client), id.into(), &request.tags)
        .await?;
    Ok(Json(tags))
}

#[utoipa::path(
    post,
    path = "/api/v1/tags/{name}/deploy",
    tag = "deployments",
    description = "Deploys every application with a tag that you can reach and reports how many deployments were queued; requires the developer role",
    params(("name" = String, Path, description = "Tag")),
    responses(
        (status = 202, body = TagDeploymentDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn deploy_tag(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(name): Path<String>,
) -> ApiResult<(StatusCode, Json<TagDeploymentDto>)> {
    let outcome = state
        .organizing
        .deploy_tag(actor(&principal, &client), &name)
        .await?;
    Ok((StatusCode::ACCEPTED, Json(outcome.into())))
}
