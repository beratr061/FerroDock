use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::SourceRecord;
use ferrodock_db::deployments::{DeploySettings, DeployTrigger};
use serde_json::json;

use super::service::DeploymentService;
use super::watch::clean_patterns;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::domains::is_compose;

const MAX_COMMAND_CHARS: usize = 2000;
const MAX_DRAIN_SECONDS: u16 = 300;
const MAX_KEPT_IMAGES: u8 = 50;
const MAX_TAG_PATTERN_CHARS: usize = 200;

fn command(value: Option<String>) -> AppResult<Option<String>> {
    let Some(text) = value.map(|text| text.trim().to_owned()) else {
        return Ok(None);
    };
    if text.chars().count() > MAX_COMMAND_CHARS || text.contains('\0') {
        return Err(
            AppError::validation("DEPLOY_COMMAND_INVALID").with_param("max", MAX_COMMAND_CHARS)
        );
    }
    Ok(Some(text).filter(|text| !text.is_empty()))
}

fn clean_trigger(trigger: DeployTrigger) -> AppResult<DeployTrigger> {
    let DeployTrigger::Tag(pattern) = trigger else {
        return Ok(trigger);
    };
    let pattern = pattern.trim();
    let valid = !pattern.is_empty()
        && pattern.chars().count() <= MAX_TAG_PATTERN_CHARS
        && !pattern.chars().any(|c| c.is_whitespace() || c.is_control());
    if valid {
        Ok(DeployTrigger::Tag(pattern.to_owned()))
    } else {
        Err(AppError::validation("DEPLOY_TAG_INVALID"))
    }
}

fn trigger_name(trigger: &DeployTrigger) -> &'static str {
    match trigger {
        DeployTrigger::Push => "push",
        DeployTrigger::Tag(_) => "tag",
        DeployTrigger::Manual => "manual",
    }
}

fn validated(settings: DeploySettings) -> AppResult<DeploySettings> {
    if settings.drain_seconds > MAX_DRAIN_SECONDS {
        return Err(
            AppError::validation("DEPLOY_DRAIN_INVALID").with_param("max", MAX_DRAIN_SECONDS)
        );
    }
    if !(1..=MAX_KEPT_IMAGES).contains(&settings.kept_images) {
        return Err(
            AppError::validation("DEPLOY_KEPT_IMAGES_INVALID").with_param("max", MAX_KEPT_IMAGES)
        );
    }
    Ok(DeploySettings {
        watch_paths: clean_patterns(&settings.watch_paths)?,
        pre_deploy_command: command(settings.pre_deploy_command)?,
        post_deploy_command: command(settings.post_deploy_command)?,
        drain_seconds: settings.drain_seconds,
        kept_images: settings.kept_images,
        trigger: clean_trigger(settings.trigger)?,
    })
}

impl DeploymentService {
    pub async fn settings(&self, principal: &Principal, id: Id) -> AppResult<DeploySettings> {
        self.owned_application(principal, id).await?;
        self.repos.deployments.settings(id).await
    }

    pub async fn replace_settings(
        &self,
        actor: Actor<'_>,
        id: Id,
        settings: DeploySettings,
    ) -> AppResult<DeploySettings> {
        actor.principal.require(Role::Developer)?;
        let application = self.owned_application(actor.principal, id).await?;
        let settings = validated(settings)?;
        let commands =
            settings.pre_deploy_command.is_some() || settings.post_deploy_command.is_some();
        if commands && is_compose(&application) {
            return Err(AppError::validation("DEPLOY_COMMAND_COMPOSE_UNSUPPORTED"));
        }
        if !settings.watch_paths.is_empty() && matches!(application.source, SourceRecord::Image(_))
        {
            return Err(AppError::validation("WATCH_PATHS_NOT_APPLICABLE"));
        }
        if matches!(settings.trigger, DeployTrigger::Tag(_))
            && matches!(application.source, SourceRecord::Image(_))
        {
            return Err(AppError::validation("DEPLOY_TAG_NOT_APPLICABLE"));
        }
        self.repos
            .deployments
            .replace_settings(id, settings.clone())
            .await?;
        let details = json!({
            "watch_paths": settings.watch_paths,
            "pre_deploy": settings.pre_deploy_command.is_some(),
            "post_deploy": settings.post_deploy_command.is_some(),
            "drain_seconds": settings.drain_seconds,
            "kept_images": settings.kept_images,
            "trigger": trigger_name(&settings.trigger),
        });
        self.audit
            .change(actor, "deployment.settings_changed", id, details)
            .await;
        Ok(settings)
    }
}
