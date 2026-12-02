use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message as Mail, Tokio1Executor};

use super::{Message, Sensitive, unreachable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailSecurity {
    Tls,
    Starttls,
    None,
}

#[derive(Clone)]
pub struct EmailTarget {
    pub host: String,
    pub port: u16,
    pub security: MailSecurity,
    pub credentials: Option<(String, Sensitive)>,
    pub from: String,
    pub to: Vec<String>,
}

impl std::fmt::Debug for EmailTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmailTarget")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

pub fn is_mailbox(address: &str) -> bool {
    address.parse::<Mailbox>().is_ok()
}

fn mailbox(address: &str) -> AppResult<Mailbox> {
    address
        .parse()
        .map_err(|_| AppError::validation("NOTIFICATION_EMAIL_INVALID"))
}

fn compose(target: &EmailTarget, message: &Message) -> AppResult<Mail> {
    let mut builder = Mail::builder()
        .from(mailbox(&target.from)?)
        .subject(message.title.replace(char::is_control, " "))
        .header(ContentType::TEXT_PLAIN);
    for address in &target.to {
        builder = builder.to(mailbox(address)?);
    }
    builder.body(message.text()).map_err(AppError::internal)
}

fn transport(
    target: &EmailTarget,
    timeout: Duration,
) -> AppResult<AsyncSmtpTransport<Tokio1Executor>> {
    let parameters = || TlsParameters::new(target.host.clone()).map_err(|error| failure(&error));
    let tls = match target.security {
        MailSecurity::Tls => Tls::Wrapper(parameters()?),
        MailSecurity::Starttls => Tls::Required(parameters()?),
        MailSecurity::None => Tls::None,
    };
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&target.host)
        .port(target.port)
        .timeout(Some(timeout))
        .tls(tls);
    if let Some((username, password)) = &target.credentials {
        let credentials = Credentials::new(username.clone(), password.to_string());
        builder = builder.credentials(credentials);
    }
    Ok(builder.build())
}

fn failure(error: &lettre::transport::smtp::Error) -> AppError {
    let Some(status) = error.status().map(u16::from) else {
        return unreachable(error.to_string());
    };
    let kind = if error.is_transient() {
        ErrorKind::Unavailable
    } else {
        ErrorKind::Validation
    };
    AppError::new(kind, "NOTIFICATION_REJECTED").with_param("status", status)
}

pub(super) async fn send(
    target: &EmailTarget,
    message: &Message,
    timeout: Duration,
) -> AppResult<()> {
    let mail = compose(target, message)?;
    let sending = transport(target, timeout)?;
    tokio::time::timeout(timeout * 2, sending.send(mail))
        .await
        .map_err(unreachable)?
        .map(|_| ())
        .map_err(|error| failure(&error))
}
