use ferrodock_core::crypto::hex;
use ferrodock_core::{AppError, AppResult};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Client, RequestBuilder};
use serde_json::json;
use sha2::Sha256;

use super::{Message, Sensitive, clipped};

const PUSH_LIMIT: usize = 1000;
const NTFY_URGENT: u8 = 4;
const NTFY_NORMAL: u8 = 3;
const GOTIFY_URGENT: u8 = 8;
const GOTIFY_NORMAL: u8 = 4;
const SIGNATURE_HEADER: &str = "X-FerroDock-Signature";

pub(super) fn ntfy(
    http: &Client,
    (server, topic): (&str, &str),
    token: Option<&Sensitive>,
    message: &Message,
) -> RequestBuilder {
    let mut body = json!({
        "topic": topic,
        "title": message.title,
        "message": clipped(&message.body, PUSH_LIMIT),
        "priority": if message.urgent { NTFY_URGENT } else { NTFY_NORMAL },
    });
    if let Some(link) = &message.link {
        body["click"] = json!(link);
    }
    let request = super::json(http.post(server), &body);
    match token {
        Some(token) => request.bearer_auth(token.as_str()),
        None => request,
    }
}

pub(super) fn gotify(
    http: &Client,
    server: &str,
    token: &Sensitive,
    message: &Message,
) -> RequestBuilder {
    let mut body = json!({
        "title": message.title,
        "message": clipped(&message.body, PUSH_LIMIT),
        "priority": if message.urgent { GOTIFY_URGENT } else { GOTIFY_NORMAL },
    });
    if let Some(link) = &message.link {
        body["extras"] = json!({ "client::notification": { "click": { "url": link } } });
    }
    super::json(http.post(format!("{server}/message")), &body)
        .header("X-Gotify-Key", token.as_str())
}

pub(super) fn signature(secret: &str, body: &[u8]) -> AppResult<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(AppError::internal)?;
    mac.update(body);
    Ok(format!("sha256={}", hex(&mac.finalize().into_bytes())))
}

pub(super) fn webhook(
    http: &Client,
    url: &str,
    secret: Option<&Sensitive>,
    message: &Message,
) -> AppResult<RequestBuilder> {
    let request = super::json(http.post(url), &message.payload);
    match secret {
        Some(secret) => {
            let signed = signature(secret, message.payload.to_string().as_bytes())?;
            Ok(request.header(SIGNATURE_HEADER, signed))
        }
        None => Ok(request),
    }
}
