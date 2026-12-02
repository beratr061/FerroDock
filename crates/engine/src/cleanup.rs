use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::CleanupRepo;
use ferrodock_db::cleanup::{CLEANUP_JOB, CleanupRunRecord, CleanupScope, CleanupTrigger};
use ferrodock_db::jobs::JobRecord;
use ferrodock_infra::disk::disk_usage;
use ferrodock_infra::docker::DockerEngine;
use time::OffsetDateTime;
use tokio::sync::RwLockWriteGuard;
use tokio_util::sync::CancellationToken;

use crate::jobs::{Activity, JobHandler, payload_id};
use crate::units::readable_size;
use crate::updater::UpdateLauncher;

const SCHEDULED_CACHE_AGE: &str = "24h";
const BUSY_RETRY: Duration = Duration::from_secs(10);
const BUSY_LIMIT: Duration = Duration::from_hours(2);

#[derive(Clone)]
pub struct CleanupContext {
    pub docker: DockerEngine,
    pub repo: Arc<dyn CleanupRepo>,
    pub updates: UpdateLauncher,
    pub events: Arc<dyn EventBus>,
    pub data_dir: PathBuf,
    pub activity: Activity,
}

impl std::fmt::Debug for CleanupContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CleanupContext")
    }
}

#[derive(Debug)]
pub struct CleanupHandler {
    ctx: CleanupContext,
}

impl CleanupHandler {
    pub fn new(ctx: CleanupContext) -> Self {
        Self { ctx }
    }

    async fn idle(&self) -> RwLockWriteGuard<'_, ()> {
        loop {
            if let Ok(guard) = self.ctx.activity.try_write() {
                return guard;
            }
            tokio::time::sleep(BUSY_RETRY).await;
        }
    }

    async fn protected_images(&self) -> AppResult<HashSet<String>> {
        let mut protected: HashSet<String> =
            self.ctx.repo.kept_images().await?.into_iter().collect();
        let update = self.ctx.updates.status().await?;
        protected.extend(update.and_then(|record| record.from_image));
        Ok(protected)
    }

    async fn sweep(&self, scope: CleanupScope, trigger: CleanupTrigger) -> AppResult<i64> {
        let docker = &self.ctx.docker;
        match scope {
            CleanupScope::Containers => {
                let now = OffsetDateTime::now_utc().unix_timestamp();
                docker.remove_stopped_containers(now).await
            }
            CleanupScope::Images => {
                let protected = self.protected_images().await?;
                docker.remove_unused_images(&protected).await
            }
            CleanupScope::BuildCache => {
                let scheduled = trigger == CleanupTrigger::Schedule;
                let keep = scheduled.then_some(SCHEDULED_CACHE_AGE);
                docker.prune_build_cache(keep).await
            }
            CleanupScope::Networks => docker.remove_unused_networks().await.map(|()| 0),
            CleanupScope::Volumes => docker.remove_anonymous_volumes().await.map(|()| 0),
        }
    }

    fn available(&self) -> Option<i64> {
        let usage = disk_usage(&self.ctx.data_dir)?;
        i64::try_from(usage.available_bytes).ok()
    }

    async fn clean(&self, run: &CleanupRunRecord) -> AppResult<()> {
        let _idle = tokio::time::timeout(BUSY_LIMIT, self.idle())
            .await
            .map_err(|_| AppError::conflict("CLEANUP_SERVER_BUSY"))?;
        let before = self.available();
        let mut reported = 0;
        for scope in &run.scopes {
            reported += self.sweep(*scope, run.trigger).await?;
        }
        let freed = before.zip(self.available()).map(|(old, new)| new - old);
        let reclaimed = reported.max(freed.unwrap_or(0));
        self.ctx.repo.record_reclaimed(run.id, reclaimed).await
    }

    async fn find(&self, job: &JobRecord) -> AppResult<CleanupRunRecord> {
        self.ctx
            .repo
            .cleanup(payload_id(job, "run_id")?)
            .await?
            .ok_or_else(|| AppError::not_found("CLEANUP_NOT_FOUND"))
    }
}

#[async_trait]
impl JobHandler for CleanupHandler {
    fn kind(&self) -> &'static str {
        CLEANUP_JOB
    }

    async fn run(&self, job: &JobRecord, cancel: CancellationToken) -> AppResult<()> {
        let run = self.find(job).await?;
        tokio::select! {
            () = cancel.cancelled() => Err(AppError::conflict("CLEANUP_CANCELLED")),
            result = self.clean(&run) => result,
        }
    }

    async fn finished(&self, job: &JobRecord) {
        let Ok(run) = self.find(job).await else {
            return;
        };
        let mut notice = Notice::new(NoticeKind::CleanupFinished, None, "")
            .error(run.error_code)
            .link("/settings");
        if let Some(bytes) = run.reclaimed_bytes {
            notice = notice.detail(NoticeField::Reclaimed, readable_size(bytes));
        }
        self.ctx.events.publish(DomainEvent::Notice(notice));
    }
}
