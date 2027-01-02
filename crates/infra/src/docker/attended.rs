use std::time::Duration;

use ferrodock_core::AppResult;
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use super::DockerEngine;
use super::exec_pipe::PipeOutput;
use crate::deploy_log::DeployLog;
use crate::process::cancelled;

pub(crate) const MARKER: &str = "FERRODOCK_RUN";
pub(crate) const STOP_GRACE: Duration = Duration::from_secs(5);
const MAX_OUTPUT_BYTES: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttendedEnd {
    Exited(i64),
    TimedOut,
}

#[derive(Debug, Clone, Copy)]
pub struct AttendedCommand<'a> {
    pub container: &'a str,
    pub script: &'a str,
    pub run_id: ferrodock_core::Id,
    pub timeout: Duration,
}

pub fn run_marker(run_id: ferrodock_core::Id) -> String {
    format!("{MARKER}={run_id}")
}

pub(crate) fn stop_script(marker: &str, signal: &str) -> String {
    format!(
        "for p in /proc/[0-9]*; do grep -q '{marker}' \"$p/environ\" 2>/dev/null \
         && kill -{signal} \"${{p#/proc/}}\" 2>/dev/null; done; true"
    )
}

pub(crate) async fn record_output(mut output: PipeOutput, log: &DeployLog) -> AppResult<()> {
    let mut pending = Vec::new();
    let mut room = MAX_OUTPUT_BYTES;
    while let Some(chunk) = output.next().await {
        let chunk = chunk?;
        if room == 0 {
            continue;
        }
        pending.extend_from_slice(&chunk[..chunk.len().min(room)]);
        room = room.saturating_sub(chunk.len());
        if let Some(end) = pending.iter().rposition(|byte| *byte == b'\n') {
            let rest = pending.split_off(end + 1);
            write_lines(&pending, log).await;
            pending = rest;
        }
        if room == 0 {
            log.step("Output limit reached; the rest is not recorded")
                .await;
        }
    }
    write_lines(&pending, log).await;
    Ok(())
}

async fn write_lines(bytes: &[u8], log: &DeployLog) {
    for line in String::from_utf8_lossy(bytes).lines() {
        log.line(line).await;
    }
}

impl DockerEngine {
    pub async fn run_attended(
        &self,
        command: AttendedCommand<'_>,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<AttendedEnd> {
        let marker = run_marker(command.run_id);
        let merged = format!("exec 2>&1\n{}", command.script);
        let pipe = self
            .open_marked_pipe(command.container, &merged, &marker)
            .await?;
        let finished = tokio::select! {
            () = cancel.cancelled() => None,
            result = tokio::time::timeout(command.timeout, record_output(pipe.stdout, log)) => {
                Some(result)
            }
        };
        match finished {
            Some(Ok(recorded)) => {
                recorded?;
                let code = self.shell_exit_code(pipe.done.exec_id()).await;
                Ok(AttendedEnd::Exited(code.unwrap_or(-1)))
            }
            Some(Err(_)) => {
                self.stop_marked(command.container, &marker).await;
                Ok(AttendedEnd::TimedOut)
            }
            None => {
                self.stop_marked(command.container, &marker).await;
                Err(cancelled())
            }
        }
    }

    pub async fn stop_marked(&self, container: &str, marker: &str) {
        self.signal_marked(container, marker, "TERM").await;
        tokio::time::sleep(STOP_GRACE).await;
        self.signal_marked(container, marker, "KILL").await;
    }

    async fn signal_marked(&self, container: &str, marker: &str, signal: &str) {
        let script = stop_script(marker, signal);
        let Ok(mut pipe) = self.open_pipe(container, &script, false).await else {
            return;
        };
        while pipe.stdout.next().await.is_some() {}
    }
}
