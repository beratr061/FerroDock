use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_db::cleanup::{CleanupSettings, CleanupTrigger};
use ferrodock_infra::disk::{DiskUsage, disk_usage};
use time::OffsetDateTime;

use super::service::CleanupService;
use crate::schedule;

const REMIND_EVERY: Duration = Duration::from_hours(12);
const CLEAN_AGAIN_AFTER: time::Duration = time::Duration::hours(6);

impl CleanupService {
    pub async fn run_due(&self, now: OffsetDateTime) -> AppResult<bool> {
        let settings = self.settings().await?;
        if !settings.enabled || settings.next_run_at > now {
            return Ok(false);
        }
        let next = schedule::next_after(&settings.schedule, &settings.timezone, now)?;
        let repo = &self.parts.repo;
        if !repo.advance_cleanup(settings.next_run_at, next).await? || self.is_active().await? {
            return Ok(false);
        }
        self.enqueue(CleanupTrigger::Schedule, settings.scopes)
            .await?;
        Ok(true)
    }

    pub async fn watch_disk(&self, now: OffsetDateTime) -> AppResult<()> {
        match disk_usage(&self.parts.data_dir) {
            Some(usage) => self.react(usage, now).await,
            None => Ok(()),
        }
    }

    pub async fn react(&self, usage: DiskUsage, now: OffsetDateTime) -> AppResult<()> {
        let settings = self.settings().await?;
        if usage.used_percent < settings.disk_percent {
            return Ok(());
        }
        let notice = Notice::new(NoticeKind::DiskHigh, None, "")
            .detail(NoticeField::Usage, format!("{}%", usage.used_percent))
            .link("/settings")
            .at_most_every(REMIND_EVERY, "disk.high");
        self.parts.events.publish(DomainEvent::Notice(notice));
        self.clean_full_disk(settings, now).await
    }

    async fn clean_full_disk(
        &self,
        settings: CleanupSettings,
        now: OffsetDateTime,
    ) -> AppResult<()> {
        let runs = self.parts.repo.cleanups().await?;
        let recent = runs.iter().any(|run| {
            run.trigger == CleanupTrigger::Disk && now - run.created_at < CLEAN_AGAIN_AFTER
        });
        if !settings.clean_when_full || recent || self.is_active().await? {
            return Ok(());
        }
        self.enqueue(CleanupTrigger::Disk, settings.scopes).await
    }
}
