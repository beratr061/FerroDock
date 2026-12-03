use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_db::previews::PreviewSettings;
use serde_json::json;

use super::naming::clean_pattern;
use super::service::PreviewService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::domains::is_compose;

const DEFAULT_PORT: u16 = 3000;
const DEFAULT_LIMIT: u16 = 5;
const MAX_LIMIT: u16 = 50;
const MAX_LABEL_CHARS: usize = 100;

fn filled(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

pub(super) fn is_connected(application: &ApplicationRecord) -> bool {
    matches!(&application.source, SourceRecord::Git(git) if git.connection_id.is_some())
}

fn check(application: &ApplicationRecord, settings: &PreviewSettings) -> AppResult<()> {
    if settings.enabled && !is_connected(application) {
        return Err(AppError::validation("PREVIEW_CONNECTION_REQUIRED"));
    }
    if settings.container_port == 0 {
        return Err(AppError::validation("DOMAIN_PORT_INVALID"));
    }
    if !(1..=MAX_LIMIT).contains(&settings.max_previews) {
        return Err(AppError::validation("PREVIEW_LIMIT_INVALID").with_param("max", MAX_LIMIT));
    }
    if is_compose(application) && settings.service.is_none() {
        return Err(AppError::validation("DOMAIN_SERVICE_REQUIRED"));
    }
    let label = settings.required_label.as_deref().unwrap_or_default();
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(
            AppError::validation("PREVIEW_LABEL_INVALID").with_param("max", MAX_LABEL_CHARS)
        );
    }
    Ok(())
}

fn validated(
    application: &ApplicationRecord,
    settings: PreviewSettings,
) -> AppResult<PreviewSettings> {
    let settings = PreviewSettings {
        host_pattern: filled(settings.host_pattern)
            .map(|pattern| clean_pattern(&pattern, &application.slug))
            .transpose()?,
        service: filled(settings.service).filter(|_| is_compose(application)),
        required_label: filled(settings.required_label),
        ..settings
    };
    check(application, &settings)?;
    Ok(settings)
}

impl PreviewService {
    pub async fn settings(&self, principal: &Principal, id: Id) -> AppResult<PreviewSettings> {
        self.find(principal.organization_id, id).await?;
        if let Some(settings) = self.parts.previews.preview_settings(id).await? {
            return Ok(settings);
        }
        let domain = self.parts.domain_repo.list(id).await?.into_iter().next();
        Ok(PreviewSettings {
            enabled: false,
            host_pattern: None,
            container_port: domain
                .as_ref()
                .map_or(DEFAULT_PORT, |domain| domain.container_port),
            https: domain.as_ref().is_some_and(|domain| domain.https),
            service: domain.and_then(|domain| domain.service),
            max_previews: DEFAULT_LIMIT,
            required_label: None,
        })
    }

    pub async fn replace_settings(
        &self,
        actor: Actor<'_>,
        id: Id,
        settings: PreviewSettings,
    ) -> AppResult<PreviewSettings> {
        actor.principal.require(Role::Developer)?;
        let application = self.find(actor.principal.organization_id, id).await?;
        if application.preview_of.is_some() {
            return Err(AppError::validation("PREVIEW_NOT_APPLICABLE"));
        }
        let settings = validated(&application, settings)?;
        if settings.enabled && settings.host_pattern.is_none() {
            self.parts.domains.free_preview_host(&application).await?;
        }
        self.parts
            .previews
            .save_preview_settings(id, settings.clone())
            .await?;
        let metadata = json!({
            "enabled": settings.enabled,
            "host_pattern": settings.host_pattern,
            "max_previews": settings.max_previews,
            "required_label": settings.required_label,
        });
        self.audit
            .change(actor, "preview.settings_changed", id, metadata)
            .await;
        Ok(settings)
    }
}
