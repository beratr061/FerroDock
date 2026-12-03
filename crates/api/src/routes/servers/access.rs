use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use ferrodock_core::{AppError, AppResult, Id};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::PanelTerminalDto;
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

const PANEL: &str = "panel";

pub(crate) fn server_ref(value: &str) -> AppResult<Option<Id>> {
    if value == PANEL {
        return Ok(None);
    }
    Uuid::parse_str(value)
        .map(|id| Some(id.into()))
        .map_err(|_| AppError::not_found("SERVER_NOT_FOUND"))
}

#[utoipa::path(
    get,
    path = "/api/v1/panel-terminal",
    tag = "servers",
    description = "Tells whether shells and scheduled commands may run on the panel's own server; requires the owner role",
    responses((status = 200, body = PanelTerminalDto), (status = 403, body = ErrorEnvelope))
)]
pub async fn get_panel_terminal(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<PanelTerminalDto>> {
    let enabled = state.servers.panel_terminal(&principal).await?;
    Ok(Json(PanelTerminalDto { enabled }))
}

#[utoipa::path(
    put,
    path = "/api/v1/panel-terminal",
    tag = "servers",
    description = "Allows or forbids shells and scheduled commands on the panel's own server; requires the owner role",
    request_body = PanelTerminalDto,
    responses((status = 204), (status = 403, body = ErrorEnvelope))
)]
pub async fn set_panel_terminal(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<PanelTerminalDto>,
) -> ApiResult<StatusCode> {
    state
        .servers
        .set_panel_terminal(actor(&principal, &client), request.enabled)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(get_panel_terminal, set_panel_terminal),
    components(schemas(PanelTerminalDto))
)]
pub(super) struct PanelServerApi;

pub(super) fn panel_server_routes() -> Router<AppState> {
    Router::new().route(
        "/panel-terminal",
        get(get_panel_terminal).put(set_panel_terminal),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_is_addressed_by_name() {
        let id = Id::new();
        assert_eq!(server_ref("panel").ok(), Some(None));
        assert_eq!(server_ref(&id.to_string()).ok(), Some(Some(id)));
        assert!(server_ref("local").is_err());
    }
}
