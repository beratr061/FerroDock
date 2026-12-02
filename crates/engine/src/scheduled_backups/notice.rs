use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_core::{AppResult, Id};
use ferrodock_db::backups::RunOutcome;
use ferrodock_db::jobs::JobRecord;
use ferrodock_domain::scheduled_backups::{target_label, target_path};

use super::BackupJobContext;
use crate::units::readable_size;

impl BackupJobContext {
    pub(super) async fn announce(
        &self,
        job: &JobRecord,
        run_id: Id,
        outcome: &RunOutcome,
    ) -> AppResult<()> {
        let Some((run, organization_id)) = self.runs.run(run_id).await?.zip(job.organization_id)
        else {
            return Ok(());
        };
        let repos = (self.databases.as_ref(), self.applications.as_ref());
        let subject = target_label(repos, organization_id, &run.target).await?;
        let kind = if outcome.error_code.is_none() {
            NoticeKind::BackupSucceeded
        } else {
            NoticeKind::BackupFailed
        };
        let mut notice = Notice::new(kind, Some(organization_id), subject)
            .error(outcome.error_code.clone())
            .link(target_path(&run.target));
        if let Some(destination_id) = run.destination_id
            && let Some(destination) = self
                .destinations
                .destination(organization_id, destination_id)
                .await?
        {
            notice = notice.detail(NoticeField::Destination, destination.name);
        }
        if let Some(size) = outcome.size_bytes {
            notice = notice.detail(NoticeField::Size, readable_size(size));
        }
        self.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }
}
