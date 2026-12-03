use ferrodock_domain::deployments::{DeploySettings, DeployTrigger};
use ferrodock_domain::runtime_config::ApplicationFile;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct DeployRequest {
    #[serde(default)]
    pub rebuild: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeployTriggerDto {
    #[default]
    Push,
    Tag,
    Manual,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DeploySettingsDto {
    #[serde(default)]
    pub trigger: DeployTriggerDto,
    pub tag_pattern: Option<String>,
    pub watch_paths: Vec<String>,
    pub pre_deploy_command: Option<String>,
    pub post_deploy_command: Option<String>,
    pub drain_seconds: u16,
    pub kept_images: u8,
}

impl From<DeploySettings> for DeploySettingsDto {
    fn from(settings: DeploySettings) -> Self {
        let (trigger, tag_pattern) = match settings.trigger {
            DeployTrigger::Push => (DeployTriggerDto::Push, None),
            DeployTrigger::Tag(pattern) => (DeployTriggerDto::Tag, Some(pattern)),
            DeployTrigger::Manual => (DeployTriggerDto::Manual, None),
        };
        Self {
            trigger,
            tag_pattern,
            watch_paths: settings.watch_paths,
            pre_deploy_command: settings.pre_deploy_command,
            post_deploy_command: settings.post_deploy_command,
            drain_seconds: settings.drain_seconds,
            kept_images: settings.kept_images,
        }
    }
}

impl From<DeploySettingsDto> for DeploySettings {
    fn from(settings: DeploySettingsDto) -> Self {
        Self {
            trigger: match settings.trigger {
                DeployTriggerDto::Push => DeployTrigger::Push,
                DeployTriggerDto::Tag => {
                    DeployTrigger::Tag(settings.tag_pattern.unwrap_or_default())
                }
                DeployTriggerDto::Manual => DeployTrigger::Manual,
            },
            watch_paths: settings.watch_paths,
            pre_deploy_command: settings.pre_deploy_command,
            post_deploy_command: settings.post_deploy_command,
            drain_seconds: settings.drain_seconds,
            kept_images: settings.kept_images,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApplicationFileDto {
    pub path: String,
    pub size_bytes: i32,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: OffsetDateTime,
}

impl From<ApplicationFile> for ApplicationFileDto {
    fn from(file: ApplicationFile) -> Self {
        Self {
            path: file.path,
            size_bytes: file.size_bytes,
            updated_at: file.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SaveFileRequest {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FileContentDto {
    pub content: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FilePathQuery {
    pub path: String,
}
