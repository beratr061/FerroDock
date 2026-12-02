use axum::Json;
use axum::extract::{Path, Query, State};
use ferrodock_core::{AppError, AppResult};
use ferrodock_domain::variables::SharedScope;
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::super::actor;
use crate::dto::{ReplaceVariablesRequest, RevealedVariableDto, VariableDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SharedScopeDto {
    Organization,
    Project,
    Environment,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SharedScopeQuery {
    #[param(inline)]
    pub scope: SharedScopeDto,
    pub owner_id: Option<Uuid>,
}

impl SharedScopeQuery {
    fn resolve(&self) -> AppResult<SharedScope> {
        let owner = || {
            self.owner_id
                .map(Into::into)
                .ok_or_else(|| AppError::validation("SHARED_SCOPE_OWNER_REQUIRED"))
        };
        Ok(match self.scope {
            SharedScopeDto::Organization => SharedScope::Organization,
            SharedScopeDto::Project => SharedScope::Project(owner()?),
            SharedScopeDto::Environment => SharedScope::Environment(owner()?),
        })
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/shared-variables",
    tag = "variables",
    description = "Lists variables shared by the organization, a project or an environment; applications use them as ${{scope.KEY}}. Secret values are omitted",
    params(SharedScopeQuery),
    responses((status = 200, body = Vec<VariableDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn list_shared_variables(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<SharedScopeQuery>,
) -> ApiResult<Json<Vec<VariableDto>>> {
    let scope = query.resolve()?;
    let variables = state.shared_variables.list(&principal, scope).await?;
    Ok(Json(variables.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    put,
    path = "/api/v1/shared-variables",
    tag = "variables",
    description = "Replaces the shared variables of one scope; send a null value to keep an existing secret. Applies to each application on its next deployment",
    params(SharedScopeQuery),
    request_body = ReplaceVariablesRequest,
    responses(
        (status = 200, body = Vec<VariableDto>),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn replace_shared_variables(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Query(query): Query<SharedScopeQuery>,
    Json(request): Json<ReplaceVariablesRequest>,
) -> ApiResult<Json<Vec<VariableDto>>> {
    let inputs = request.variables.into_iter().map(Into::into).collect();
    let variables = state
        .shared_variables
        .replace(actor(&principal, &client), query.resolve()?, inputs)
        .await?;
    Ok(Json(variables.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/shared-variables/{key}/reveal",
    tag = "variables",
    description = "Returns one shared secret; every reveal is written to the audit log",
    params(("key" = String, Path, description = "Variable name"), SharedScopeQuery),
    responses(
        (status = 200, body = RevealedVariableDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn reveal_shared_variable(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(key): Path<String>,
    Query(query): Query<SharedScopeQuery>,
) -> ApiResult<Json<RevealedVariableDto>> {
    let value = state
        .shared_variables
        .reveal(actor(&principal, &client), query.resolve()?, &key)
        .await?;
    Ok(Json(RevealedVariableDto { value }))
}
