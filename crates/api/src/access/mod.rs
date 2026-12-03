mod rules;

use axum::extract::{FromRequestParts, MatchedPath, RawPathParams};
use axum::http::request::Parts;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_domain::auth::{Principal, ProjectAccess};
use uuid::Uuid;

use self::rules::{Area, rule_for};
use crate::state::AppState;

async fn first_id(parts: &mut Parts) -> Option<Id> {
    let params = RawPathParams::from_request_parts(parts, &()).await.ok()?;
    let (_, value) = params.iter().next()?;
    Uuid::parse_str(value).ok().map(Id::from)
}

fn refuse(reason: &'static str) -> AppError {
    AppError::forbidden().with_param("reason", reason)
}

pub(crate) async fn authorize(
    state: &AppState,
    principal: &Principal,
    parts: &mut Parts,
) -> AppResult<()> {
    let path = parts
        .extensions
        .get::<MatchedPath>()
        .map(|matched| matched.as_str().to_owned())
        .ok_or_else(AppError::forbidden)?;
    let rule = rule_for(&parts.method, &path);
    principal.require_scope(rule.scope)?;
    if rule.session_only && principal.session_id.is_none() {
        return Err(refuse("SESSION_REQUIRED"));
    }
    if matches!(principal.projects, ProjectAccess::Only(_)) {
        require_area(state, principal, rule.area, parts).await?;
    }
    if rule.sensitive && !principal.confirmed {
        return Err(refuse("CONFIRMATION_REQUIRED"));
    }
    Ok(())
}

async fn require_area(
    state: &AppState,
    principal: &Principal,
    area: Area,
    parts: &mut Parts,
) -> AppResult<()> {
    match area {
        Area::Shared => Ok(()),
        Area::Organization => principal.require_project(None),
        Area::Project => match first_id(parts).await {
            Some(id) => state.teams.require_resource(principal, id).await,
            None => principal.require_project(None),
        },
    }
}
