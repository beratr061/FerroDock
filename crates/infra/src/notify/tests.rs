use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use super::push::signature;
use super::{Channel, Message, Notifier};

#[derive(Debug, Clone, Default)]
struct Received {
    line: String,
    headers: String,
    body: String,
}

impl Received {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_default()
    }
}

fn message() -> Message {
    Message {
        title: "Deployment failed: <shop> @everyone".to_owned(),
        body: "Error: BUILD_FAILED".to_owned(),
        link: Some("https://panel.example.com/applications/1".to_owned()),
        urgent: true,
        payload: json!({ "event": "deployment.failed" }),
    }
}

async fn read_request(stream: &mut TcpStream) -> std::io::Result<Received> {
    let mut reader = BufReader::new(stream);
    let mut received = Received::default();
    reader.read_line(&mut received.line).await?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        if line.trim().is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        received.headers.push_str(&line);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).await?;
    received.body = String::from_utf8_lossy(&body).into_owned();
    Ok(received)
}

async fn exchange(
    status: &'static str,
    channel: impl FnOnce(String) -> Channel,
) -> AppResult<(AppResult<()>, Received)> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(AppError::internal)?;
    let address = listener.local_addr().map_err(AppError::internal)?;
    let server = format!("http://{address}");
    let seen = Arc::new(Mutex::new(Received::default()));
    let record = seen.clone();
    let serving = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await?;
        *record.lock().await = read_request(&mut stream).await?;
        let reply = format!(
            "HTTP/1.1 {status}\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
        stream.write_all(reply.as_bytes()).await
    });
    let mut notifier = Notifier::new("ferrodock-test")?;
    notifier.telegram_api.clone_from(&server);
    let sent = notifier.send(&channel(server), &message()).await;
    serving
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)?;
    let received = seen.lock().await.clone();
    Ok((sent, received))
}

fn secret(value: &str) -> Zeroizing<String> {
    Zeroizing::new(value.to_owned())
}

fn telegram(_server: String) -> Channel {
    Channel::Telegram {
        token: secret("123:hidden"),
        chat_id: "-1001".to_owned(),
        thread_id: Some(7),
    }
}

#[tokio::test]
async fn chat_messages_cannot_mention_or_inject_links() -> AppResult<()> {
    let url = Zeroizing::new;
    let (sent, slack) = exchange("200 OK", |server| Channel::Slack { url: url(server) }).await?;
    sent?;
    let text = slack.json()["text"].to_string();
    assert!(text.contains("&lt;shop&gt;") && text.contains("BUILD_FAILED"));

    let (sent, discord) = exchange("204 No Content", |server| Channel::Discord {
        url: url(server),
    })
    .await?;
    sent?;
    assert_eq!(discord.json()["allowed_mentions"], json!({ "parse": [] }));

    let (sent, received) = exchange("200 OK", telegram).await?;
    sent?;
    assert!(
        received
            .line
            .starts_with("POST /bot123:hidden/sendMessage ")
    );
    assert_eq!(received.json()["message_thread_id"], 7);
    assert!(received.json().get("parse_mode").is_none());
    Ok(())
}

#[tokio::test]
async fn push_services_receive_their_token_and_priority() -> AppResult<()> {
    let (sent, ntfy) = exchange("200 OK", |server| Channel::Ntfy {
        server,
        topic: "deploys".to_owned(),
        token: Some(secret("tk_1")),
    })
    .await?;
    sent?;
    assert!(ntfy.headers.contains("Bearer tk_1"));
    assert_eq!(ntfy.json()["topic"], "deploys");
    assert_eq!(ntfy.json()["priority"], 4);

    let token = secret("app");
    let (sent, gotify) = exchange("200 OK", |server| Channel::Gotify { server, token }).await?;
    sent?;
    assert!(gotify.line.starts_with("POST /message "));
    let headers = gotify.headers.to_ascii_lowercase();
    assert!(headers.contains("x-gotify-key: app"));
    Ok(())
}

#[tokio::test]
async fn webhooks_are_signed_over_the_exact_body() -> AppResult<()> {
    let (sent, received) = exchange("200 OK", |url| Channel::Webhook {
        url,
        signing_secret: Some(secret("s3cret")),
    })
    .await?;
    sent?;
    let expected = signature("s3cret", received.body.as_bytes())?;
    assert!(received.headers.contains(&expected));
    assert_eq!(received.json()["event"], "deployment.failed");
    Ok(())
}

fn expect_error(sent: AppResult<()>) -> AppResult<AppError> {
    match sent {
        Ok(()) => Err(AppError::internal("the message was accepted")),
        Err(error) => Ok(error),
    }
}

#[tokio::test]
async fn refusals_and_redirects_are_errors_without_the_secret() -> AppResult<()> {
    for (status, kind) in [
        ("404 Not Found", ErrorKind::Validation),
        ("503 Service Unavailable", ErrorKind::Unavailable),
        ("302 Found", ErrorKind::Validation),
    ] {
        let (sent, _) = exchange(status, telegram).await?;
        let error = expect_error(sent)?;
        assert_eq!(error.code(), "NOTIFICATION_REJECTED");
        assert_eq!(error.kind(), kind);
        assert!(!format!("{error:?}").contains("hidden"));
    }
    let mut offline = Notifier::new("ferrodock-test")?;
    offline.telegram_api = "http://127.0.0.1:1".to_owned();
    let channel = telegram(String::new());
    let error = expect_error(offline.send(&channel, &message()).await)?;
    assert_eq!(error.code(), "NOTIFICATION_UNREACHABLE");
    assert!(!format!("{error:?}").contains("hidden"));
    Ok(())
}
