use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_db::WorkloadOwnerRepo;
use ferrodock_domain::notifications::NotificationService;
use ferrodock_engine::updater::{UpdateLauncher, UpdateStatus};
use ferrodock_infra::docker::DockerEngine;
use tokio_util::sync::CancellationToken;

const CRASH_REMINDER: Duration = Duration::from_hours(6);
const UPDATE_REMINDER: Duration = Duration::from_hours(24 * 30);
const FIRST_UPDATE_CHECK: Duration = Duration::from_mins(5);
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_hours(24);

#[derive(Clone)]
pub struct CrashMonitor {
    pub owners: Arc<dyn WorkloadOwnerRepo>,
    pub events: Arc<dyn EventBus>,
}

impl CrashMonitor {
    pub async fn inspect(
        &self,
        docker: &DockerEngine,
        containers: impl IntoIterator<Item = String>,
    ) {
        for container in containers {
            if let Err(error) = self.report(docker, &container).await {
                tracing::warn!(code = error.code(), "crash loop check failed");
            }
        }
    }

    async fn report(&self, docker: &DockerEngine, container: &str) -> AppResult<()> {
        let Some((owner_id, state)) = docker.crash_loop(container).await else {
            return Ok(());
        };
        let Some(owner) = self.owners.workload_owner(owner_id).await? else {
            return Ok(());
        };
        let section = if owner.is_database {
            "databases"
        } else {
            "applications"
        };
        let mut notice = Notice::new(
            NoticeKind::CrashLoop,
            Some(owner.organization_id),
            owner.name,
        )
        .detail(NoticeField::Restarts, state.restarts.to_string())
        .link(format!("/{section}/{}", owner.id))
        .at_most_every(CRASH_REMINDER, container);
        if let Some(code) = state.last_exit_code {
            notice = notice.detail(NoticeField::ExitCode, code.to_string());
        }
        self.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }
}

async fn check_update(
    updates: &UpdateLauncher,
    notifications: &NotificationService,
    events: &dyn EventBus,
) -> AppResult<()> {
    if !notifications.is_wanted(NoticeKind::UpdateAvailable).await? {
        return Ok(());
    }
    if let UpdateStatus::Available { latest, .. } = updates.check().await? {
        let version = latest.to_string();
        let notice = Notice::new(NoticeKind::UpdateAvailable, None, "")
            .detail(NoticeField::Version, version.clone())
            .link("/settings/updates")
            .at_most_every(UPDATE_REMINDER, version);
        events.publish(DomainEvent::Notice(notice));
    }
    Ok(())
}

pub fn watch_updates(
    updates: UpdateLauncher,
    notifications: NotificationService,
    events: Arc<dyn EventBus>,
    shutdown: CancellationToken,
) {
    tokio::spawn(async move {
        let mut wait = FIRST_UPDATE_CHECK;
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(wait) => {}
            }
            wait = UPDATE_CHECK_INTERVAL;
            if let Err(error) = check_update(&updates, &notifications, events.as_ref()).await {
                tracing::debug!(code = error.code(), "update check failed");
            }
        }
    });
}
