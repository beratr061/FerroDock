use std::time::Duration;

use ferrodock_core::{AppResult, Id};
use futures_util::stream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{SshHost, quote};
use crate::deploy_log::DeployLog;
use crate::docker::AttendedEnd;
use crate::docker::attended::{MARKER, STOP_GRACE, record_output, stop_script};
use crate::process::cancelled;

impl SshHost {
    pub async fn run_attended(
        &self,
        (run_id, script): (Id, &str),
        timeout: Duration,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<AttendedEnd> {
        let marker = format!("{MARKER}={run_id}");
        let command = format!("{marker} exec sh -c {}", quote(script));
        let work = tokio::time::timeout(timeout, self.follow(&command, log));
        let finished = tokio::select! {
            () = cancel.cancelled() => None,
            result = work => Some(result),
        };
        match finished {
            Some(Ok(status)) => Ok(AttendedEnd::Exited(status?)),
            Some(Err(_)) => {
                self.stop_marked(&marker).await;
                Ok(AttendedEnd::TimedOut)
            }
            None => {
                self.stop_marked(&marker).await;
                Err(cancelled())
            }
        }
    }

    async fn follow(&self, command: &str, log: &DeployLog) -> AppResult<i64> {
        let (sender, receiver) = mpsc::unbounded_channel::<Vec<u8>>();
        let chunks = stream::unfold(receiver, |mut receiver| async move {
            receiver.recv().await.map(|chunk| (Ok(chunk), receiver))
        });
        let running = async move {
            self.run_with(command, tokio::io::empty(), &mut |data| {
                let _ = sender.send(data.to_vec());
            })
            .await
        };
        let (output, recorded) = tokio::join!(running, record_output(Box::pin(chunks), log));
        recorded?;
        Ok(output?.status.map_or(-1, i64::from))
    }

    async fn stop_marked(&self, marker: &str) {
        let _ = self.run(&stop_script(marker, "TERM")).await;
        tokio::time::sleep(STOP_GRACE).await;
        let _ = self.run(&stop_script(marker, "KILL")).await;
    }
}
