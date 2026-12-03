use ferrodock_core::{AppError, AppResult};
use russh::ChannelMsg;
use russh::client::Msg;
use russh::{ChannelReadHalf, ChannelWriteHalf};
use tokio::io::AsyncRead;

use super::pool::SshHost;
use super::session::unreachable;

const STDERR: u32 = 1;
const MAX_OUTPUT: usize = 1024 * 1024;

#[derive(Debug, Default)]
pub struct RemoteOutput {
    pub status: Option<u32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

fn keep(buffer: &mut Vec<u8>, data: &[u8]) {
    let room = MAX_OUTPUT.saturating_sub(buffer.len());
    buffer.extend_from_slice(&data[..data.len().min(room)]);
}

impl RemoteOutput {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn ok(self, code: &'static str) -> AppResult<Self> {
        if self.status == Some(0) {
            return Ok(self);
        }
        let detail = String::from_utf8_lossy(&self.stderr).trim().to_owned();
        Err(AppError::validation(code).with_param("detail", detail))
    }
}

async fn send(channel: ChannelWriteHalf<Msg>, input: impl AsyncRead + Unpin) {
    if channel.data(input).await.is_ok() {
        let _ = channel.eof().await;
    }
}

async fn receive(
    mut channel: ChannelReadHalf,
    on_data: &mut (dyn FnMut(&[u8]) + Send),
) -> RemoteOutput {
    let mut output = RemoteOutput::default();
    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { data } => {
                on_data(&data);
                keep(&mut output.stdout, &data);
            }
            ChannelMsg::ExtendedData { data, ext: STDERR } => {
                on_data(&data);
                keep(&mut output.stderr, &data);
            }
            ChannelMsg::ExitStatus { exit_status } => output.status = Some(exit_status),
            _ => {}
        }
    }
    output
}

impl SshHost {
    pub async fn run(&self, command: &str) -> AppResult<RemoteOutput> {
        self.run_with(command, tokio::io::empty(), &mut |_| {})
            .await
    }

    pub async fn run_with(
        &self,
        command: &str,
        input: impl AsyncRead + Unpin + Send,
        on_data: &mut (dyn FnMut(&[u8]) + Send),
    ) -> AppResult<RemoteOutput> {
        let channel = self.session().await?.open_channel().await?;
        channel.exec(true, command).await.map_err(unreachable)?;
        let (reader, writer) = channel.split();
        let received = receive(reader, on_data);
        tokio::pin!(received);
        let sent = send(writer, input);
        tokio::pin!(sent);
        tokio::select! {
            output = &mut received => Ok(output),
            () = &mut sent => Ok(received.await),
        }
    }
}
