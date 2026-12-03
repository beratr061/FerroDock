use ferrodock_domain::previews::{Preview, PreviewSettings};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::DeploymentStatusDto;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PreviewSettingsDto {
    pub enabled: bool,
    pub host_pattern: Option<String>,
    pub container_port: u16,
    pub service: Option<String>,
    pub https: bool,
    pub max_previews: u16,
    pub required_label: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreviewDto {
    pub application_id: Uuid,
    pub number: i64,
    pub title: String,
    pub web_url: String,
    pub branch: String,
    pub commit_sha: String,
    pub url: Option<String>,
    pub removing: bool,
    pub status: Option<DeploymentStatusDto>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct VariableSetQuery {
    #[serde(default)]
    pub preview: bool,
}

impl From<PreviewSettings> for PreviewSettingsDto {
    fn from(settings: PreviewSettings) -> Self {
        Self {
            enabled: settings.enabled,
            host_pattern: settings.host_pattern,
            container_port: settings.container_port,
            service: settings.service,
            https: settings.https,
            max_previews: settings.max_previews,
            required_label: settings.required_label,
        }
    }
}

impl From<PreviewSettingsDto> for PreviewSettings {
    fn from(settings: PreviewSettingsDto) -> Self {
        Self {
            enabled: settings.enabled,
            host_pattern: settings.host_pattern,
            container_port: settings.container_port,
            service: settings.service,
            https: settings.https,
            max_previews: settings.max_previews,
            required_label: settings.required_label,
        }
    }
}

impl From<Preview> for PreviewDto {
    fn from(preview: Preview) -> Self {
        let record = preview.record;
        Self {
            application_id: record.application_id.as_uuid(),
            number: record.number,
            title: record.title,
            web_url: record.web_url,
            branch: preview.branch,
            commit_sha: record.commit_sha,
            url: preview.url,
            removing: record.removing,
            status: preview
                .last_deployment
                .map(|deployment| deployment.status.into()),
            created_at: record.created_at,
        }
    }
}
