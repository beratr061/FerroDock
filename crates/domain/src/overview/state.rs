use ferrodock_db::jobs::JobStatus;
use ferrodock_infra::docker::ContainerPhase;

use crate::databases::DatabaseStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    Running,
    Deploying,
    Unhealthy,
    Stopped,
    Failed,
    NotDeployed,
    Unknown,
}

fn is_troubled(phase: ContainerPhase) -> bool {
    matches!(
        phase,
        ContainerPhase::Restarting | ContainerPhase::Unhealthy
    )
}

fn from_containers(phases: &[ContainerPhase]) -> ServiceState {
    let any = |wanted: ContainerPhase| phases.contains(&wanted);
    let running = any(ContainerPhase::Running);
    if phases.iter().copied().any(is_troubled) || (running && any(ContainerPhase::Exited)) {
        ServiceState::Unhealthy
    } else if running {
        ServiceState::Running
    } else {
        ServiceState::Stopped
    }
}

pub(super) fn application_state(
    last: Option<JobStatus>,
    phases: Option<&[ContainerPhase]>,
) -> ServiceState {
    if matches!(last, Some(JobStatus::Queued | JobStatus::Running)) {
        return ServiceState::Deploying;
    }
    let Some(phases) = phases else {
        return ServiceState::Unknown;
    };
    let failed = last == Some(JobStatus::Failed);
    match from_containers(phases) {
        ServiceState::Stopped if failed => ServiceState::Failed,
        ServiceState::Stopped if phases.is_empty() && last.is_none() => ServiceState::NotDeployed,
        state => state,
    }
}

pub(super) fn database_state(
    status: DatabaseStatus,
    phases: Option<&[ContainerPhase]>,
) -> ServiceState {
    match (status, phases) {
        (DatabaseStatus::Deploying, _) => ServiceState::Deploying,
        (DatabaseStatus::Failed, _) => ServiceState::Failed,
        (_, None) => ServiceState::Unknown,
        (_, Some(phases)) => from_containers(phases),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: ContainerPhase = ContainerPhase::Running;
    const DONE: ContainerPhase = ContainerPhase::Completed;
    const DOWN: ContainerPhase = ContainerPhase::Exited;
    const LOOPING: ContainerPhase = ContainerPhase::Restarting;

    #[test]
    fn applications_follow_their_containers_and_last_deployment() {
        let ok = Some(JobStatus::Succeeded);
        let failed = Some(JobStatus::Failed);
        let cases: [(Option<JobStatus>, &[ContainerPhase], ServiceState); 10] = [
            (None, &[], ServiceState::NotDeployed),
            (failed, &[], ServiceState::Failed),
            (failed, &[DOWN], ServiceState::Failed),
            (failed, &[UP], ServiceState::Running),
            (ok, &[UP, DONE], ServiceState::Running),
            (ok, &[UP, DOWN], ServiceState::Unhealthy),
            (ok, &[LOOPING], ServiceState::Unhealthy),
            (ok, &[DOWN], ServiceState::Stopped),
            (ok, &[], ServiceState::Stopped),
            (Some(JobStatus::Queued), &[UP], ServiceState::Deploying),
        ];
        for (last, phases, expected) in cases {
            let state = application_state(last, Some(phases));
            assert_eq!(state, expected, "{last:?} {phases:?}");
        }
    }

    #[test]
    fn an_unreachable_server_hides_the_state() {
        let last = Some(JobStatus::Succeeded);
        assert_eq!(application_state(last, None), ServiceState::Unknown);
        let status = DatabaseStatus::Running;
        assert_eq!(database_state(status, None), ServiceState::Unknown);
        assert_eq!(
            database_state(DatabaseStatus::Failed, None),
            ServiceState::Failed
        );
        assert_eq!(database_state(status, Some(&[])), ServiceState::Stopped);
    }
}
