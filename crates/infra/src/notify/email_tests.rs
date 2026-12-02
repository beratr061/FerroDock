use ferrodock_core::{AppError, AppResult};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use super::{Channel, EmailTarget, MailSecurity, Message, Notifier};

fn reply(line: &str, in_data: &mut bool) -> Option<&'static str> {
    if *in_data && line != "." {
        return None;
    }
    *in_data = line == "DATA";
    Some(match line {
        "DATA" => "354 go\r\n",
        "QUIT" => "221 bye\r\n",
        _ => "250 ok\r\n",
    })
}

async fn smtp_session(stream: TcpStream) -> std::io::Result<String> {
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220 test\r\n").await?;
    let (mut transcript, mut in_data) = (String::new(), false);
    loop {
        let mut line = String::new();
        let read = stream.read_line(&mut line).await;
        if !matches!(read, Ok(length) if length > 0) {
            return Ok(transcript);
        }
        transcript.push_str(&line);
        if let Some(answer) = reply(line.trim_end(), &mut in_data) {
            stream.write_all(answer.as_bytes()).await?;
        }
    }
}

#[tokio::test]
async fn email_reaches_every_recipient() -> AppResult<()> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(AppError::internal)?;
    let port = listener.local_addr().map_err(AppError::internal)?.port();
    let serving = tokio::spawn(async move {
        let (stream, _) = listener.accept().await?;
        smtp_session(stream).await
    });
    let target = EmailTarget {
        host: "127.0.0.1".to_owned(),
        port,
        security: MailSecurity::None,
        credentials: None,
        from: "FerroDock <panel@example.com>".to_owned(),
        to: vec!["a@example.com".to_owned(), "b@example.com".to_owned()],
    };
    let message = Message {
        title: "Yedek alınamadı\r\nBcc: evil@example.com".to_owned(),
        body: "Hata: BACKUP_DUMP_FAILED".to_owned(),
        link: None,
        urgent: true,
        payload: Value::Null,
    };
    Notifier::new("ferrodock-test")?
        .send(&Channel::Email(target), &message)
        .await?;
    let transcript = serving
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)?;
    assert!(transcript.contains("RCPT TO:<a@example.com>"));
    assert!(transcript.contains("RCPT TO:<b@example.com>"));
    let headers = transcript.split("\r\n\r\n").next().unwrap_or_default();
    assert!(headers.contains("Subject: ") && !headers.contains("\nBcc:"));
    Ok(())
}
