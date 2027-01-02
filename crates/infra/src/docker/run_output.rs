use bollard::container::LogOutput;
use bollard::query_parameters::{LogsOptionsBuilder, WaitContainerOptions};
use ferrodock_core::AppResult;
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use super::{DockerEngine, docker_error};
use crate::deploy_log::DeployLog;
use crate::process::cancelled;

const MAX_CAPTURE: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Captured {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

fn keep(buffer: &mut Vec<u8>, bytes: &[u8]) {
    let room = MAX_CAPTURE.saturating_sub(buffer.len());
    buffer.extend_from_slice(&bytes[..bytes.len().min(room)]);
}

impl DockerEngine {
    pub(super) async fn follow_output(
        &self,
        id: &str,
        log: Option<&DeployLog>,
        cancel: &CancellationToken,
    ) -> AppResult<Captured> {
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .follow(true)
            .build();
        let mut stream = self.client.logs(id, Some(options));
        let mut captured = Captured::default();
        loop {
            let next = tokio::select! {
                () = cancel.cancelled() => return Err(cancelled()),
                next = stream.next() => next,
            };
            let Some(chunk) = next else {
                return Ok(captured);
            };
            let message = match chunk.map_err(docker_error)? {
                LogOutput::StdOut { message } => {
                    keep(&mut captured.stdout, &message);
                    message
                }
                LogOutput::StdErr { message } => {
                    keep(&mut captured.stderr, &message);
                    message
                }
                _ => continue,
            };
            if let Some(log) = log {
                for line in String::from_utf8_lossy(&message).lines() {
                    log.line(line).await;
                }
            }
        }
    }

    pub(super) async fn exit_code(&self, id: &str) -> i64 {
        let mut waits = self.client.wait_container(id, None::<WaitContainerOptions>);
        match waits.next().await {
            Some(Ok(response)) => response.status_code,
            Some(Err(bollard::errors::Error::DockerContainerWaitError { code, .. })) => code,
            _ => -1,
        }
    }
}
