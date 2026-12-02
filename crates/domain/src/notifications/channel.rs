use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::notifications::ChannelRecord;
use ferrodock_infra::notify::{Channel, EmailTarget, MailSecurity, Sensitive};

use super::model::{ChannelSettings, EmailSecurity, settings_of};

fn required(secret: Option<Sensitive>) -> AppResult<Sensitive> {
    secret.ok_or_else(|| AppError::validation("NOTIFICATION_SECRET_REQUIRED"))
}

fn security(value: EmailSecurity) -> MailSecurity {
    match value {
        EmailSecurity::Tls => MailSecurity::Tls,
        EmailSecurity::Starttls => MailSecurity::Starttls,
        EmailSecurity::None => MailSecurity::None,
    }
}

fn reveal(record: &ChannelRecord, secrets: &SecretBox) -> AppResult<Option<Sensitive>> {
    let Some(sealed) = &record.secret_enc else {
        return Ok(None);
    };
    let bytes = secrets.decrypt(sealed)?;
    let text =
        String::from_utf8(bytes.to_vec()).map_err(|_| AppError::validation("SECRET_CORRUPTED"))?;
    Ok(Some(Sensitive::new(text)))
}

pub(super) fn open(record: &ChannelRecord, secrets: &SecretBox) -> AppResult<Channel> {
    let secret = reveal(record, secrets)?;
    Ok(match settings_of(record)? {
        ChannelSettings::Slack => Channel::Slack {
            url: required(secret)?,
        },
        ChannelSettings::Discord => Channel::Discord {
            url: required(secret)?,
        },
        ChannelSettings::Telegram { chat_id, thread_id } => Channel::Telegram {
            token: required(secret)?,
            chat_id,
            thread_id,
        },
        ChannelSettings::Ntfy { server, topic } => Channel::Ntfy {
            server,
            topic,
            token: secret,
        },
        ChannelSettings::Gotify { server } => Channel::Gotify {
            server,
            token: required(secret)?,
        },
        ChannelSettings::Webhook { url } => Channel::Webhook {
            url,
            signing_secret: secret,
        },
        ChannelSettings::Email(email) => Channel::Email(EmailTarget {
            host: email.host,
            port: email.port,
            security: security(email.security),
            credentials: match email.username {
                Some(username) => Some((username, required(secret)?)),
                None => None,
            },
            from: email.from,
            to: email.to,
        }),
    })
}
