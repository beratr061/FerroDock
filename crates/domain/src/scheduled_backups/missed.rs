use ferrodock_core::AppResult;
use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_db::backups::WatchedPolicy;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::service::ScheduledBackupService;
use super::targets::{target_label, target_path};
use crate::schedule;

const GRACE: Duration = Duration::hours(6);
const REMIND_EVERY: std::time::Duration = std::time::Duration::from_hours(24);

fn is_overdue(policy: &WatchedPolicy, now: OffsetDateTime) -> AppResult<bool> {
    let baseline = policy
        .last_success_at
        .map_or(policy.updated_at, |success| success.max(policy.updated_at));
    let expected = schedule::next_after(&policy.schedule, schedule::UTC, baseline)?;
    Ok(expected + GRACE < now)
}

impl ScheduledBackupService {
    pub async fn watch(&self, now: OffsetDateTime) -> AppResult<usize> {
        let closed = self.parts.runs.close_abandoned_runs().await?;
        if closed > 0 {
            tracing::warn!(closed, "backup runs without a job marked as failed");
        }
        let mut overdue = 0;
        for policy in self.parts.policies.watched_policies().await? {
            if is_overdue(&policy, now)? {
                self.announce_missed(&policy).await?;
                overdue += 1;
            }
        }
        Ok(overdue)
    }

    async fn announce_missed(&self, policy: &WatchedPolicy) -> AppResult<()> {
        let repos = (
            self.parts.databases.as_ref(),
            self.parts.applications.as_ref(),
        );
        let subject = target_label(repos, policy.organization_id, &policy.target).await?;
        let last = policy
            .last_success_at
            .and_then(|success| success.format(&Rfc3339).ok())
            .unwrap_or_else(|| "-".to_owned());
        let path = target_path(&policy.target);
        let notice = Notice::new(
            NoticeKind::BackupMissed,
            Some(policy.organization_id),
            subject,
        )
        .detail(NoticeField::LastSuccess, last)
        .at_most_every(REMIND_EVERY, path.clone())
        .link(path);
        self.parts.events.publish(DomainEvent::Notice(notice));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use ferrodock_core::Id;
    use ferrodock_db::backups::BackupTarget;
    use time::macros::datetime;

    use super::*;

    fn policy(last_success_at: Option<OffsetDateTime>) -> WatchedPolicy {
        WatchedPolicy {
            target: BackupTarget::Database(Id::new()),
            organization_id: Id::new(),
            schedule: "0 3 * * *".to_owned(),
            last_success_at,
            updated_at: datetime!(2026-01-01 00:00 UTC),
        }
    }

    #[test]
    fn a_backup_is_overdue_only_after_the_grace_period() -> AppResult<()> {
        let done = Some(datetime!(2026-01-05 03:01 UTC));
        assert!(!is_overdue(&policy(done), datetime!(2026-01-06 08:59 UTC))?);
        assert!(is_overdue(&policy(done), datetime!(2026-01-06 09:01 UTC))?);
        assert!(!is_overdue(&policy(None), datetime!(2026-01-01 08:00 UTC))?);
        assert!(is_overdue(&policy(None), datetime!(2026-01-02 00:00 UTC))?);
        Ok(())
    }
}
