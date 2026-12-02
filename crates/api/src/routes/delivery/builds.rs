use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use crate::dto::{BuildSuggestionDto, ComposePreviewDto, DetectBuildRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::Auth;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/applications/detect-build",
    tag = "applications",
    description = "Looks at the file list of a repository and suggests how to build it, best match first. Stored credentials are used only when the given application already clones from the same URL",
    request_body = DetectBuildRequest,
    responses(
        (status = 200, body = Vec<BuildSuggestionDto>),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn detect_build(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Json(request): Json<DetectBuildRequest>,
) -> ApiResult<Json<Vec<BuildSuggestionDto>>> {
    let found = state
        .applications
        .detect_build(&principal, request.into())
        .await?;
    Ok(Json(found.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/compose-preview",
    tag = "applications",
    description = "Returns the compose document of the last deployment as Docker receives it, with the networks and labels FerroDock adds. Variable references are left unresolved",
    params(("id" = Uuid, Path, description = "Application id")),
    responses(
        (status = 200, body = ComposePreviewDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn preview_compose(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ComposePreviewDto>> {
    let document = state
        .applications
        .compose_preview(&principal, id.into())
        .await?;
    Ok(Json(ComposePreviewDto { document }))
}
