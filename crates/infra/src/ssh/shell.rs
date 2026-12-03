use ferrodock_core::AppResult;
use futures_util::stream;
use russh::client::Msg;
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf};
use std::sync::{Arc, Mutex, PoisonError};

use super::pool::SshHost;
use super::session::unreachable;
use crate::docker::{ShellInput, ShellOutput, ShellSize};

const TERMINAL: &str = "xterm-256color";

pub struct RemoteShell {
    pub output: ShellOutput,
    pub input: ShellInput,
    pub control: RemoteShellControl,
}

impl std::fmt::Debug for RemoteShell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RemoteShell")
    }
}

#[derive(Clone)]
pub struct RemoteShellControl {
    channel: Arc<ChannelWriteHalf<Msg>>,
    exit: Arc<Mutex<Option<i64>>>,
}

impl std::fmt::Debug for RemoteShellControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RemoteShellControl")
    }
}

impl RemoteShellControl {
    pub async fn resize(&self, size: ShellSize) -> AppResult<()> {
        self.channel
            .window_change(u32::from(size.columns), u32::from(size.rows), 0, 0)
            .await
            .map_err(unreachable)
    }

    pub fn exit_code(&self) -> Option<i64> {
        *self.exit.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn close(&self) {
        let _ = self.channel.close().await;
    }
}

fn output(channel: ChannelReadHalf, exit: Arc<Mutex<Option<i64>>>) -> ShellOutput {
    Box::pin(stream::unfold(
        (channel, exit),
        |(mut channel, exit)| async move {
            while let Some(message) = channel.wait().await {
                match message {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                        return Some((Ok(data.to_vec()), (channel, exit)));
                    }
                    ChannelMsg::ExitStatus { exit_status } => {
                        *exit.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some(i64::from(exit_status));
                    }
                    _ => {}
                }
            }
            None
        },
    ))
}

impl SshHost {
    pub async fn open_shell(&self, size: ShellSize) -> AppResult<RemoteShell> {
        let channel = self.session().await?.open_channel().await?;
        let (columns, rows) = (u32::from(size.columns), u32::from(size.rows));
        channel
            .request_pty(false, TERMINAL, columns, rows, 0, 0, &[])
            .await
            .map_err(unreachable)?;
        channel.request_shell(true).await.map_err(unreachable)?;
        let (reader, writer) = channel.split();
        let exit = Arc::new(Mutex::new(None));
        Ok(RemoteShell {
            input: Box::pin(writer.make_writer()),
            output: output(reader, exit.clone()),
            control: RemoteShellControl {
                channel: Arc::new(writer),
                exit,
            },
        })
    }
}
