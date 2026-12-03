use ferrodock_core::AppResult;
use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_db::deployments::DeploymentRecord;
use ferrodock_db::jobs::{JobRecord, JobStatus};
use ferrodock_domain::previews::PreviewState;

use super::DeployHandler;

const SHORT_COMMIT: usize = 8;

fn kind(status: JobStatus) -> Option<NoticeKind> {
    match status {
        JobStatus::Succeeded => Some(NoticeKind::DeploymentSucceeded),
        JobStatus::Failed => Some(NoticeKind::DeploymentFailed),
        _ => None,
    }
}

fn preview_state(deployment: &DeploymentRecord) -> Option<PreviewState> {
    match deployment.status {
        JobStatus::Succeeded => Some(PreviewState::Ready),
        JobStatus::Failed => Some(PreviewState::Failed),
        JobStatus::Cancelled if deployment.started_at.is_some() => Some(PreviewState::Failed),
        _ => None,
    }
}

impl DeployHandler {
    pub(super) async fn notify(
        &self,
        job: &JobRecord,
        deployment: DeploymentRecord,
    ) -> AppResult<()> {
        let Some(organization_id) = job.organization_id else {
            return Ok(());
        };
        let application = self
            .ctx
            .applications
            .find(organization_id, deployment.application_id)
            .await?;
        let Some(application) = application else {
            return Ok(());
        };
        if let Some(state) = preview_state(&deployment) {
            self.ctx.reporter.report(&application, state).await;
        }
        let Some(kind) = kind(deployment.status) else {
            return Ok(());
        };
        let mut notice = Notice::new(kind, Some(organization_id), application.name)
            .error(deployment.error_code)
            .link(format!("/applications/{}", application.id));
        if let Some(commit) = deployment.commit_sha {
            let short: String = commit.chars().take(SHORT_COMMIT).collect();
            notice = notice.detail(NoticeField::Commit, short);
        }
        self.ctx.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }
}
