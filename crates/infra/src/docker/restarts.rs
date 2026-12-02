use bollard::models::{ContainerInspectResponse, ContainerStateStatusEnum};
use ferrodock_core::Id;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::DockerEngine;
use super::databases::DATABASE_LABEL;
use super::workloads::APPLICATION_LABEL;

const LOOP_RESTARTS: i64 = 3;
const STABLE_AFTER: Duration = Duration::minutes(5);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RestartState {
    pub restarts: i64,
    pub crash_looping: bool,
    pub last_exit_code: Option<i64>,
}

fn started_recently(started_at: Option<&str>, now: OffsetDateTime) -> bool {
    started_at
        .and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok())
        .is_some_and(|started| now - started < STABLE_AFTER)
}

fn judge(details: &ContainerInspectResponse, now: OffsetDateTime) -> RestartState {
    let restarts = details.restart_count.unwrap_or(0);
    let state = details.state.as_ref();
    let status = state.and_then(|state| state.status);
    let restarting = status == Some(ContainerStateStatusEnum::RESTARTING);
    let running = status == Some(ContainerStateStatusEnum::RUNNING);
    let recent = started_recently(state.and_then(|state| state.started_at.as_deref()), now);
    RestartState {
        restarts,
        crash_looping: restarts >= LOOP_RESTARTS && (restarting || (running && recent)),
        last_exit_code: state.and_then(|state| state.exit_code).filter(|_| !running),
    }
}

fn owner(details: &ContainerInspectResponse) -> Option<Id> {
    let labels = details.config.as_ref()?.labels.as_ref()?;
    labels
        .get(APPLICATION_LABEL)
        .or_else(|| labels.get(DATABASE_LABEL))?
        .parse()
        .ok()
}

impl DockerEngine {
    pub async fn crash_loop(&self, id: &str) -> Option<(Id, RestartState)> {
        let details = self.client.inspect_container(id, None).await.ok()?;
        let state = judge(&details, OffsetDateTime::now_utc());
        owner(&details)
            .filter(|_| state.crash_looping)
            .zip(Some(state))
    }

    pub async fn restart_state(&self, id: &str) -> RestartState {
        self.client
            .inspect_container(id, None)
            .await
            .map(|details| judge(&details, OffsetDateTime::now_utc()))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use bollard::models::ContainerState;
    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-01-01 12:00 UTC);

    fn judged(restarts: i64, status: ContainerStateStatusEnum, started: &str) -> bool {
        let details = ContainerInspectResponse {
            restart_count: Some(restarts),
            state: Some(ContainerState {
                status: Some(status),
                started_at: Some(started.to_owned()),
                ..ContainerState::default()
            }),
            ..ContainerInspectResponse::default()
        };
        judge(&details, NOW).crash_looping
    }

    #[test]
    fn flags_repeated_recent_restarts_only() {
        let running = ContainerStateStatusEnum::RUNNING;
        assert!(judged(5, running, "2026-01-01T11:59:30.5Z"));
        assert!(!judged(5, running, "2026-01-01T09:00:00Z"));
        assert!(!judged(1, running, "2026-01-01T11:59:30Z"));
        let waiting = ContainerStateStatusEnum::RESTARTING;
        assert!(judged(3, waiting, "2026-01-01T09:00:00Z"));
    }
}
