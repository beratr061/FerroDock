use reqwest::{Client, RequestBuilder};
use serde_json::json;

use super::{Message, clipped};

const SLACK_LIMIT: usize = 3000;
const DISCORD_LIMIT: usize = 2000;
const TELEGRAM_LIMIT: usize = 4096;

fn slack_escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(super) fn slack(http: &Client, url: &str, message: &Message) -> RequestBuilder {
    let text = slack_escaped(&clipped(&message.text(), SLACK_LIMIT));
    let body = json!({ "text": text, "unfurl_links": false });
    super::json(http.post(url), &body)
}

pub(super) fn discord(http: &Client, url: &str, message: &Message) -> RequestBuilder {
    let body = json!({
        "content": clipped(&message.text(), DISCORD_LIMIT),
        "allowed_mentions": { "parse": [] },
    });
    super::json(http.post(url), &body)
}

pub(super) fn telegram(
    http: &Client,
    url: &str,
    (chat_id, thread_id): (&str, Option<i64>),
    message: &Message,
) -> RequestBuilder {
    let mut body = json!({
        "chat_id": chat_id,
        "text": clipped(&message.text(), TELEGRAM_LIMIT),
        "link_preview_options": { "is_disabled": true },
    });
    if let Some(thread_id) = thread_id {
        body["message_thread_id"] = json!(thread_id);
    }
    super::json(http.post(url), &body)
}
