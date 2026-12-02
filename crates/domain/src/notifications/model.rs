use ferrodock_core::notice::NoticeKind;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::notifications::ChannelRecord;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailSecurity {
    Tls,
    Starttls,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailSettings {
    pub host: String,
    pub port: u16,
    pub security: EmailSecurity,
    pub username: Option<String>,
    pub from: String,
    pub to: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChannelSettings {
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
    Email(EmailSettings),
}

impl ChannelSettings {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Slack => "slack",
            Self::Discord => "discord",
            Self::Telegram { .. } => "telegram",
            Self::Ntfy { .. } => "ntfy",
            Self::Gotify { .. } => "gotify",
            Self::Webhook { .. } => "webhook",
            Self::Email(_) => "email",
        }
    }

    pub fn needs_secret(&self) -> bool {
        match self {
            Self::Slack | Self::Discord | Self::Telegram { .. } | Self::Gotify { .. } => true,
            Self::Ntfy { .. } | Self::Webhook { .. } => false,
            Self::Email(email) => email.username.is_some(),
        }
    }

    pub(super) fn sends_secret_to_same_place(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Ntfy { server: a, .. }, Self::Ntfy { server: b, .. })
            | (Self::Gotify { server: a }, Self::Gotify { server: b })
            | (Self::Webhook { url: a }, Self::Webhook { url: b }) => a == b,
            (Self::Email(a), Self::Email(b)) => {
                (&a.host, a.port, a.security, &a.username)
                    == (&b.host, b.port, b.security, &b.username)
            }
            _ => self.kind() == other.kind(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    En,
    Tr,
}

impl Language {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Tr => "tr",
        }
    }

    pub(super) fn parse(value: &str) -> Self {
        if value == "tr" { Self::Tr } else { Self::En }
    }
}

#[derive(Debug, Clone)]
pub struct NotificationChannel {
    pub id: Id,
    pub name: String,
    pub settings: ChannelSettings,
    pub has_secret: bool,
    pub events: Vec<NoticeKind>,
    pub language: Language,
    pub enabled: bool,
    pub last_error_code: Option<String>,
    pub last_sent_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[derive(Clone)]
pub struct ChannelInput {
    pub name: String,
    pub settings: ChannelSettings,
    pub secret: Option<Zeroizing<String>>,
    pub events: Vec<NoticeKind>,
    pub language: Language,
    pub enabled: bool,
}

impl std::fmt::Debug for ChannelInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChannelInput")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

pub(super) fn settings_of(record: &ChannelRecord) -> AppResult<ChannelSettings> {
    serde_json::from_value(record.settings.clone()).map_err(AppError::internal)
}

impl TryFrom<ChannelRecord> for NotificationChannel {
    type Error = AppError;

    fn try_from(record: ChannelRecord) -> AppResult<Self> {
        Ok(Self {
            id: record.id,
            settings: settings_of(&record)?,
            name: record.name,
            has_secret: record.secret_enc.is_some(),
            events: record
                .events
                .iter()
                .filter_map(|event| NoticeKind::parse(event))
                .collect(),
            language: Language::parse(&record.locale),
            enabled: record.enabled,
            last_error_code: record.last_error_code,
            last_sent_at: record.last_sent_at,
            created_at: record.created_at,
        })
    }
}
