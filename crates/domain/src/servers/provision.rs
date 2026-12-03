use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::servers::{ServerCheck, ServerRecord, ServerReport, ServerStatus};
use ferrodock_infra::ssh::{HostFacts, RemoteOutput, SshHost, quote};
use serde_json::json;

use super::proxy::{acme_email, proxy_settings};
use super::report::Answers;
use super::service::ServerService;
use crate::audit::Actor;
use crate::auth::Role;

const CHECK: &str = include_str!("scripts/check.sh");
const SETUP: &str = include_str!("scripts/setup.sh");
const PROXY: &str = include_str!("scripts/proxy.sh");
const PROXY_SETTINGS_FILE: &str = "/etc/ferrodock/traefik/traefik.yml";
const SETUP_TIMEOUT: Duration = Duration::from_mins(20);
const KEPT_OUTPUT: usize = 16 * 1024;

type Transcript = Arc<Mutex<Vec<u8>>>;

fn keep(transcript: &Transcript, data: &[u8]) {
    let mut kept = transcript.lock().unwrap_or_else(PoisonError::into_inner);
    kept.extend_from_slice(data);
    let surplus = kept.len().saturating_sub(KEPT_OUTPUT);
    kept.drain(..surplus);
}

fn command(ssh: &SshHost, as_root: bool, arguments: &[&str]) -> String {
    let shell = if as_root && !ssh.is_root() {
        "sudo -n sh -s --"
    } else {
        "sh -s --"
    };
    arguments.iter().fold(shell.to_owned(), |line, value| {
        format!("{line} {}", quote(value))
    })
}

pub(super) fn refused(code: &str) -> ServerCheck {
    ServerCheck {
        status: ServerStatus::Failed,
        error_code: Some(code.to_owned()),
        host_key: None,
        address: None,
        report: None,
    }
}

fn settled(facts: HostFacts, report: ServerReport) -> ServerCheck {
    ServerCheck {
        status: if report.missing.is_empty() {
            ServerStatus::Ready
        } else {
            ServerStatus::New
        },
        error_code: None,
        host_key: Some(facts.host_key),
        address: Some(facts.address.to_string()),
        report: Some(report),
    }
}

fn failed(server_id: Id, error: &AppError) -> ServerCheck {
    tracing::warn!(%server_id, ?error, "server not usable");
    refused(error.code())
}

impl ServerService {
    pub async fn check(&self, actor: Actor<'_>, id: Id) -> AppResult<ServerRecord> {
        actor.principal.require(Role::Owner)?;
        let server = self.idle(actor.principal, id).await?;
        if server.status != ServerStatus::Ready {
            self.parts.fleet.disconnect(id);
        }
        self.recheck(&server).await?;
        self.owned(actor.principal, id).await
    }

    pub(super) async fn recheck(&self, server: &ServerRecord) -> AppResult<()> {
        let check = self.examine(server).await;
        self.parts.repo.record_check(server.id, check).await
    }

    async fn examine(&self, server: &ServerRecord) -> ServerCheck {
        match self.inspect(server).await {
            Ok((facts, report)) => settled(facts, report),
            Err(error) => failed(server.id, &error),
        }
    }

    async fn inspect(&self, server: &ServerRecord) -> AppResult<(HostFacts, ServerReport)> {
        let ssh = self.parts.fleet.ssh(server).await?;
        let facts = ssh.connect().await?;
        let data_dir = self.parts.data_dir.to_string_lossy();
        let output = run(&ssh, &command(&ssh, false, &[&data_dir]), CHECK, None)
            .await?
            .ok("SERVER_CHECK_FAILED")?
            .text();
        let answers = Answers::parse(&output);
        if answers.has("panel") {
            return Err(AppError::conflict("SERVER_IS_PANEL"));
        }
        let mut report = answers.report(server.proxy_enabled);
        if report.missing.is_empty() {
            ssh.docker().await?.info().await?;
        }
        let known = server.report.as_ref();
        report.setup_output = known.and_then(|known| known.setup_output.clone());
        Ok((facts, report))
    }

    pub async fn set_up(
        &self,
        actor: Actor<'_>,
        id: Id,
        email: Option<&str>,
    ) -> AppResult<ServerRecord> {
        actor.principal.require(Role::Owner)?;
        let email = acme_email(email)?;
        let server = self.check(actor, id).await?;
        if server.status == ServerStatus::Failed {
            return Ok(server);
        }
        if !self.parts.repo.begin_setup(id).await? {
            return Err(AppError::conflict("SERVER_SETUP_RUNNING"));
        }
        self.parts
            .audit
            .change(actor, "server.setup_started", id, json!({}))
            .await;
        tokio::spawn(self.clone().prepare(server, email));
        self.owned(actor.principal, id).await
    }

    async fn prepare(self, server: ServerRecord, email: Option<String>) {
        let transcript = Transcript::default();
        let work = self.install(&server, email.as_deref(), &transcript);
        let mut check = match tokio::time::timeout(SETUP_TIMEOUT, work).await {
            Ok(Ok(())) => self.examine(&server).await,
            Ok(Err(error)) => failed(server.id, &error),
            Err(_) => refused("SERVER_SETUP_TIMED_OUT"),
        };
        let mut report = check.report.or(server.report).unwrap_or_default();
        let kept = std::mem::take(&mut *transcript.lock().unwrap_or_else(PoisonError::into_inner));
        report.setup_output = Some(String::from_utf8_lossy(&kept).replace('\0', ""));
        check.report = Some(report);
        if let Err(error) = self.parts.repo.record_check(server.id, check).await {
            tracing::warn!(code = error.code(), "server setup result not saved");
        }
    }

    async fn install(
        &self,
        server: &ServerRecord,
        email: Option<&str>,
        transcript: &Transcript,
    ) -> AppResult<()> {
        let ssh = self.parts.fleet.ssh(server).await?;
        let data_dir = self.parts.data_dir.to_string_lossy();
        let setup = command(&ssh, true, &[&server.username, &data_dir]);
        run(&ssh, &setup, SETUP, Some(transcript))
            .await?
            .ok("SERVER_SETUP_FAILED")?;
        self.parts.fleet.disconnect(server.id);
        let ssh = self.parts.fleet.ssh(server).await?;
        ssh.docker().await?.ensure_network().await?;
        if server.proxy_enabled {
            keep(transcript, b"Starting the proxy\n");
            let settings = proxy_settings(email);
            ssh.write_file(PROXY_SETTINGS_FILE, settings.as_bytes())
                .await?;
        }
        let wanted = if server.proxy_enabled { "on" } else { "off" };
        run(
            &ssh,
            &command(&ssh, false, &[wanted]),
            PROXY,
            Some(transcript),
        )
        .await?
        .ok("SERVER_PROXY_FAILED")
        .map(|_| ())
    }
}

async fn run(
    ssh: &SshHost,
    command: &str,
    script: &str,
    transcript: Option<&Transcript>,
) -> AppResult<RemoteOutput> {
    ssh.run_with(command, script.as_bytes(), &mut |data| {
        if let Some(transcript) = transcript {
            keep(transcript, data);
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_end_of_long_output_is_kept() {
        let transcript = Transcript::default();
        keep(&transcript, &vec![b'a'; KEPT_OUTPUT]);
        keep(&transcript, b"end");
        let kept = transcript.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(kept.len(), KEPT_OUTPUT);
        assert!(kept.ends_with(b"end"));
    }
}
