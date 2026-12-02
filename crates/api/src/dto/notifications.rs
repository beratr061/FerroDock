use ferrodock_core::notice::NoticeKind;
use ferrodock_core::{AppError, AppResult};
use ferrodock_domain::notifications::{
    ChannelInput, ChannelSettings, EmailSecurity, EmailSettings, Language, NotificationChannel,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Password;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EmailSecurityDto {
    Tls,
    Starttls,
    None,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotificationLanguageDto {
    En,
    Tr,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EmailSettingsDto {
    pub host: String,
    pub port: u16,
    pub security: EmailSecurityDto,
    pub username: Option<String>,
    pub from: String,
    pub to: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChannelSettingsDto {
    Slack,
    Discord,
    Telegram {
        chat_id: String,
        thread_id: Option<i64>,
    },
    Ntfy {
        server: String,
        topic: String,
    },
    Gotify {
        server: String,
    },
    Webhook {
        url: String,
    },
    Email(EmailSettingsDto),
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NotificationChannelDto {
    pub id: Uuid,
    pub name: String,
    pub settings: ChannelSettingsDto,
    pub has_secret: bool,
    #[schema(example = json!(["deployment.failed"]))]
    pub events: Vec<String>,
    pub language: NotificationLanguageDto,
    pub enabled: bool,
    pub last_error_code: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_sent_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NotificationChannelRequest {
    pub name: String,
    pub settings: ChannelSettingsDto,
    #[schema(value_type = Option<String>, format = Password)]
    pub secret: Option<Password>,
    pub events: Vec<String>,
    pub language: NotificationLanguageDto,
    pub enabled: bool,
}

impl From<ChannelSettings> for ChannelSettingsDto {
    fn from(settings: ChannelSettings) -> Self {
        match settings {
            ChannelSettings::Slack => Self::Slack,
            ChannelSettings::Discord => Self::Discord,
            ChannelSettings::Telegram { chat_id, thread_id } => {
                Self::Telegram { chat_id, thread_id }
            }
            ChannelSettings::Ntfy { server, topic } => Self::Ntfy { server, topic },
            ChannelSettings::Gotify { server } => Self::Gotify { server },
            ChannelSettings::Webhook { url } => Self::Webhook { url },
            ChannelSettings::Email(email) => Self::Email(EmailSettingsDto {
                host: email.host,
                port: email.port,
                security: match email.security {
                    EmailSecurity::Tls => EmailSecurityDto::Tls,
                    EmailSecurity::Starttls => EmailSecurityDto::Starttls,
                    EmailSecurity::None => EmailSecurityDto::None,
                },
                username: email.username,
                from: email.from,
                to: email.to,
            }),
        }
    }
}

impl From<ChannelSettingsDto> for ChannelSettings {
    fn from(settings: ChannelSettingsDto) -> Self {
        match settings {
            ChannelSettingsDto::Slack => Self::Slack,
            ChannelSettingsDto::Discord => Self::Discord,
            ChannelSettingsDto::Telegram { chat_id, thread_id } => {
                Self::Telegram { chat_id, thread_id }
            }
            ChannelSettingsDto::Ntfy { server, topic } => Self::Ntfy { server, topic },
            ChannelSettingsDto::Gotify { server } => Self::Gotify { server },
            ChannelSettingsDto::Webhook { url } => Self::Webhook { url },
            ChannelSettingsDto::Email(email) => Self::Email(EmailSettings {
                host: email.host,
                port: email.port,
                security: match email.security {
                    EmailSecurityDto::Tls => EmailSecurity::Tls,
                    EmailSecurityDto::Starttls => EmailSecurity::Starttls,
                    EmailSecurityDto::None => EmailSecurity::None,
                },
                username: email.username,
                from: email.from,
                to: email.to,
            }),
        }
    }
}

impl From<NotificationChannel> for NotificationChannelDto {
    fn from(channel: NotificationChannel) -> Self {
        Self {
            id: channel.id.as_uuid(),
            name: channel.name,
            settings: channel.settings.into(),
            has_secret: channel.has_secret,
            events: channel
                .events
                .into_iter()
                .map(|event| event.as_str().to_owned())
                .collect(),
            language: match channel.language {
                Language::En => NotificationLanguageDto::En,
                Language::Tr => NotificationLanguageDto::Tr,
            },
            enabled: channel.enabled,
            last_error_code: channel.last_error_code,
            last_sent_at: channel.last_sent_at,
            created_at: channel.created_at,
        }
    }
}

impl TryFrom<NotificationChannelRequest> for ChannelInput {
    type Error = AppError;

    fn try_from(request: NotificationChannelRequest) -> AppResult<Self> {
        let unknown = || AppError::validation("NOTIFICATION_EVENT_UNKNOWN");
        Ok(Self {
            name: request.name,
            settings: request.settings.into(),
            secret: request.secret.map(Password::into_inner),
            events: request
                .events
                .iter()
                .map(|event| NoticeKind::parse(event).ok_or_else(unknown))
                .collect::<AppResult<_>>()?,
            language: match request.language {
                NotificationLanguageDto::En => Language::En,
                NotificationLanguageDto::Tr => Language::Tr,
            },
            enabled: request.enabled,
        })
    }
}
