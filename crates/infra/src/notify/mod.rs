mod chat;
mod email;
#[cfg(test)]
mod email_tests;
mod push;
#[cfg(test)]
mod tests;

use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder};
use serde_json::Value;
use zeroize::Zeroizing;

pub use self::email::{EmailTarget, MailSecurity, is_mailbox};

const TIMEOUT: Duration = Duration::from_secs(15);
const TELEGRAM_API: &str = "https://api.telegram.org";

#[derive(Debug, Clone)]
pub struct Message {
    pub title: String,
    pub body: String,
    pub link: Option<String>,
    pub urgent: bool,
    pub payload: Value,
}

pub type Sensitive = Zeroizing<String>;

#[derive(Clone)]
pub enum Channel {
    Slack {
        url: Sensitive,
    },
    Discord {
        url: Sensitive,
    },
    Telegram {
        token: Sensitive,
        chat_id: String,
        thread_id: Option<i64>,
    },
    Ntfy {
        server: String,
        topic: String,
        token: Option<Sensitive>,
    },
    Gotify {
        server: String,
        token: Sensitive,
    },
    Webhook {
        url: String,
        signing_secret: Option<Sensitive>,
    },
    Email(EmailTarget),
}

impl std::fmt::Debug for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Channel")
    }
}

#[derive(Debug, Clone)]
pub struct Notifier {
    http: Client,
    telegram_api: String,
}

impl Message {
    fn text(&self) -> String {
        let parts = [
            Some(self.title.as_str()),
            Some(self.body.as_str()),
            self.link.as_deref(),
        ];
        let filled: Vec<&str> = parts
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect();
        filled.join("\n")
    }
}

fn clipped(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut short: String = text.chars().take(limit.saturating_sub(1)).collect();
    short.push('…');
    short
}

fn unreachable(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> AppError {
    AppError::new(ErrorKind::Unavailable, "NOTIFICATION_UNREACHABLE").with_source(error)
}

fn json(request: RequestBuilder, body: &Value) -> RequestBuilder {
    request
        .header(CONTENT_TYPE, "application/json")
        .body(body.to_string())
}

async fn deliver(request: RequestBuilder) -> AppResult<()> {
    let response = request
        .send()
        .await
        .map_err(|error| unreachable(error.without_url()))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let kind = if status.is_server_error() || status.as_u16() == 429 {
        ErrorKind::Unavailable
    } else {
        ErrorKind::Validation
    };
    Err(AppError::new(kind, "NOTIFICATION_REJECTED").with_param("status", status.as_u16()))
}

impl Notifier {
    pub fn new(user_agent: &str) -> AppResult<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(user_agent)
            .redirect(Policy::none())
            .build()
            .map_err(AppError::internal)?;
        Ok(Self {
            http,
            telegram_api: TELEGRAM_API.to_owned(),
        })
    }

    pub async fn send(&self, channel: &Channel, message: &Message) -> AppResult<()> {
        let request = match channel {
            Channel::Email(target) => return email::send(target, message, TIMEOUT).await,
            Channel::Slack { url } => chat::slack(&self.http, url, message),
            Channel::Discord { url } => chat::discord(&self.http, url, message),
            Channel::Telegram {
                token,
                chat_id,
                thread_id,
            } => {
                let method = format!("{}/bot{}/sendMessage", self.telegram_api, token.as_str());
                let target = (chat_id.as_str(), *thread_id);
                chat::telegram(&self.http, &Zeroizing::new(method), target, message)
            }
            Channel::Ntfy {
                server,
                topic,
                token,
            } => push::ntfy(&self.http, (server, topic), token.as_ref(), message),
            Channel::Gotify { server, token } => push::gotify(&self.http, server, token, message),
            Channel::Webhook {
                url,
                signing_secret,
            } => push::webhook(&self.http, url, signing_secret.as_ref(), message)?,
        };
        deliver(request).await
    }
}
