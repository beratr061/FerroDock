use axum::extract::{Query, State};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use ferrodock_domain::audit::AuditQuery;
use utoipa::OpenApi;

pub(crate) use super::api_keys::{__path_create, __path_list, __path_revoke};
use super::{api_keys, backups, updates};
use crate::dto::{AuditEntryDto, AuditListQuery, AuditPageDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::Auth;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/audit-logs",
    tag = "audit",
    description = "Lists the organization's audit trail, newest first. Pass next_before from a page as before to read the next one; requires the admin role",
    params(AuditListQuery),
    responses((status = 200, body = AuditPageDto), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<AuditListQuery>,
) -> ApiResult<Json<AuditPageDto>> {
    let (entries, more) = state
        .audit
        .list(&principal, AuditQuery::from(query))
        .await?;
    Ok(Json(AuditPageDto::new(entries, more)))
}

#[derive(OpenApi)]
#[openapi(
    paths(list_audit_logs),
    components(schemas(AuditEntryDto, AuditPageDto))
)]
pub(crate) struct AuditApi;

fn system_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/system/backups",
            get(backups::list_backups).post(backups::create_backup),
        )
        .route(
            "/system/backups/{name}",
            get(backups::download_backup).delete(backups::delete_backup),
        )
        .route("/system/master-key", post(backups::export_master_key))
        .route(
            "/system/update",
            get(updates::update_overview).post(updates::start_update),
        )
        .route("/system/update/check", get(updates::check_update))
        .route("/system/update/rollback", post(updates::roll_back_update))
}

pub(crate) fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/api-keys", get(api_keys::list).post(api_keys::create))
        .route("/api-keys/{id}", delete(api_keys::revoke))
        .route("/audit-logs", get(list_audit_logs))
        .merge(system_routes())
}
