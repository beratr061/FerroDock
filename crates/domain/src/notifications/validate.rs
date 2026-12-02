use ferrodock_core::{AppError, AppResult};
use ferrodock_infra::notify::is_mailbox;

use super::model::{ChannelSettings, EmailSecurity, EmailSettings};

const MAX_URL_LEN: usize = 500;
const MAX_SECRET_LEN: usize = 1000;
const MAX_FIELD_LEN: usize = 200;
const MAX_RECIPIENTS: usize = 20;
const SLACK_PREFIX: &str = "https://hooks.slack.com/";
const DISCORD_PREFIXES: [&str; 2] = [
    "https://discord.com/api/webhooks/",
    "https://discordapp.com/api/webhooks/",
];

fn plain(value: &str, max: usize) -> Option<String> {
    let trimmed = value.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= max
        && !trimmed.chars().any(|c| c.is_control() || c.is_whitespace());
    valid.then(|| trimmed.to_owned())
}

fn url(value: &str) -> AppResult<String> {
    let invalid = || AppError::validation("NOTIFICATION_URL_INVALID");
    let url = plain(value, MAX_URL_LEN).ok_or_else(invalid)?;
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(invalid)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || url.contains('#') {
        return Err(invalid());
    }
    Ok(url)
}

fn server(value: &str) -> AppResult<String> {
    let url = url(value)?;
    if url.contains('?') {
        return Err(AppError::validation("NOTIFICATION_URL_INVALID"));
    }
    Ok(url.trim_end_matches('/').to_owned())
}

fn topic(value: &str) -> AppResult<String> {
    plain(value, 64)
        .filter(|topic| {
            topic
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        })
        .ok_or_else(|| AppError::validation("NOTIFICATION_TOPIC_INVALID"))
}

fn chat_id(value: &str) -> AppResult<String> {
    let invalid = || AppError::validation("NOTIFICATION_CHAT_INVALID");
    let chat = plain(value, 64).ok_or_else(invalid)?;
    let channel_name = chat.strip_prefix('@').is_some_and(|name| !name.is_empty());
    if channel_name || chat.parse::<i64>().is_ok() {
        Ok(chat)
    } else {
        Err(invalid())
    }
}

fn mailbox(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let valid = trimmed.len() <= MAX_FIELD_LEN
        && !trimmed.chars().any(char::is_control)
        && is_mailbox(trimmed);
    if valid {
        Ok(trimmed.to_owned())
    } else {
        Err(AppError::validation("NOTIFICATION_EMAIL_INVALID"))
    }
}

fn email(input: &EmailSettings) -> AppResult<EmailSettings> {
    let invalid = || AppError::validation("NOTIFICATION_SMTP_INVALID");
    let host = plain(&input.host, MAX_FIELD_LEN)
        .filter(|host| !host.contains(['/', '@', ':']))
        .ok_or_else(invalid)?;
    let username = match input.username.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(name) => Some(plain(name, MAX_FIELD_LEN).ok_or_else(invalid)?),
    };
    if input.port == 0 || input.to.is_empty() || input.to.len() > MAX_RECIPIENTS {
        return Err(invalid());
    }
    if username.is_some() && input.security == EmailSecurity::None {
        return Err(AppError::validation("NOTIFICATION_SMTP_PLAINTEXT"));
    }
    Ok(EmailSettings {
        host,
        port: input.port,
        security: input.security,
        username,
        from: mailbox(&input.from)?,
        to: input
            .to
            .iter()
            .map(|to| mailbox(to))
            .collect::<AppResult<_>>()?,
    })
}

pub(super) fn settings(input: &ChannelSettings) -> AppResult<ChannelSettings> {
    Ok(match input {
        ChannelSettings::Slack => ChannelSettings::Slack,
        ChannelSettings::Discord => ChannelSettings::Discord,
        ChannelSettings::Telegram {
            chat_id: chat,
            thread_id,
        } => ChannelSettings::Telegram {
            chat_id: chat_id(chat)?,
            thread_id: *thread_id,
        },
        ChannelSettings::Ntfy {
            server: host,
            topic: name,
        } => ChannelSettings::Ntfy {
            server: server(host)?,
            topic: topic(name)?,
        },
        ChannelSettings::Gotify { server: host } => ChannelSettings::Gotify {
            server: server(host)?,
        },
        ChannelSettings::Webhook { url: target } => ChannelSettings::Webhook { url: url(target)? },
        ChannelSettings::Email(input) => ChannelSettings::Email(email(input)?),
    })
}

fn is_telegram_token(secret: &str) -> bool {
    secret.split_once(':').is_some_and(|(bot, key)| {
        !bot.is_empty()
            && bot.chars().all(|c| c.is_ascii_digit())
            && !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    })
}

pub(super) fn secret(settings: &ChannelSettings, value: &str) -> AppResult<()> {
    let fits = match settings {
        ChannelSettings::Slack => value.starts_with(SLACK_PREFIX),
        ChannelSettings::Discord => DISCORD_PREFIXES.iter().any(|p| value.starts_with(p)),
        ChannelSettings::Telegram { .. } => is_telegram_token(value),
        _ => true,
    };
    let is_password = matches!(settings, ChannelSettings::Email(_));
    let clean = !value
        .chars()
        .any(|c| c.is_control() || (c.is_whitespace() && !is_password));
    if fits && clean && value.len() <= MAX_SECRET_LEN {
        Ok(())
    } else {
        Err(AppError::validation("NOTIFICATION_SECRET_INVALID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_stay_on_their_own_service() {
        let telegram = ChannelSettings::Telegram {
            chat_id: "-100".to_owned(),
            thread_id: None,
        };
        let slack = ChannelSettings::Slack;
        let discord = ChannelSettings::Discord;
        assert!(secret(&slack, "https://hooks.slack.com/services/T/B/x").is_ok());
        assert!(secret(&slack, "https://hooks.slack.com.evil.test/x").is_err());
        assert!(secret(&discord, "https://discord.com/api/webhooks/1/x").is_ok());
        assert!(secret(&discord, "http://169.254.169.254/").is_err());
        assert!(secret(&telegram, "123:AAb-_9").is_ok());
        assert!(secret(&telegram, "123:AA/../../x").is_err());
        assert!(settings(&telegram).is_ok());
    }

    #[test]
    fn servers_and_topics_are_checked() {
        assert_eq!(
            server("https://ntfy.sh/").ok().as_deref(),
            Some("https://ntfy.sh")
        );
        for bad in [
            "ntfy.sh",
            "ftp://x",
            "https://",
            "https://a@b",
            "http://a b",
        ] {
            assert!(url(bad).is_err(), "{bad}");
        }
        assert!(topic("my-topic_1").is_ok());
        assert!(topic("a/b").is_err());
        assert!(chat_id("@channel").is_ok());
        assert!(chat_id("channel").is_err());
    }

    #[test]
    fn mail_passwords_need_encryption() {
        let mut settings = EmailSettings {
            host: "smtp.example.com".to_owned(),
            port: 587,
            security: EmailSecurity::Starttls,
            username: Some("panel".to_owned()),
            from: "FerroDock <panel@example.com>".to_owned(),
            to: vec!["ops@example.com".to_owned()],
        };
        assert!(email(&settings).is_ok());
        settings.security = EmailSecurity::None;
        assert!(email(&settings).is_err());
        settings.username = None;
        assert!(email(&settings).is_ok());
        settings.to = vec!["ops@example.com\r\nBcc: x@y.z".to_owned()];
        assert!(email(&settings).is_err());
    }
}
