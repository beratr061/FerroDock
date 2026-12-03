use std::sync::Arc;

use ferrodock_core::{AppError, AppResult};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

pub(super) type Seen = Arc<Mutex<Vec<(String, String)>>>;
pub(super) type Answer = (&'static str, &'static str, &'static str);

async fn read_request(stream: &mut TcpStream) -> std::io::Result<(String, String)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).await?;
        if header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).await?;
    let request = line
        .rsplit_once(' ')
        .map_or(line.as_str(), |(request, _)| request);
    Ok((
        request.to_owned(),
        String::from_utf8_lossy(&body).into_owned(),
    ))
}

async fn answer(mut stream: TcpStream, answers: &[Answer], seen: &Seen) -> std::io::Result<()> {
    let (request, body) = read_request(&mut stream).await?;
    let (_, status, reply) = answers
        .iter()
        .find(|(expected, ..)| *expected == request)
        .copied()
        .unwrap_or(("", "404 Not Found", "{}"));
    seen.lock().await.push((request, body));
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
    stream.write_all(response.as_bytes()).await
}

pub(super) async fn host(answers: &'static [Answer]) -> AppResult<(String, Seen)> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(AppError::internal)?;
    let address = listener.local_addr().map_err(AppError::internal)?;
    let seen = Seen::default();
    let record = seen.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let _ = answer(stream, answers, &record).await;
        }
    });
    Ok((format!("http://{address}"), seen))
}
