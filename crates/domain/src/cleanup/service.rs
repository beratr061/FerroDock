use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::events::EventBus;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::CleanupRepo;
use ferrodock_db::cleanup::{
    CLEANUP_JOB, CleanupRunRecord, CleanupScope, CleanupSettings, CleanupTrigger, NewCleanupRun,
};
use ferrodock_db::jobs::{JobStatus, MAINTENANCE_QUEUE, NewJob};
use ferrodock_infra::disk::{DiskUsage, disk_usage};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::audit::{Actor, AuditLog, AuditRecord};
use crate::auth::{Principal, Role};
use crate::schedule;

const DEFAULT_SCHEDULE: &str = "0 4 * * 0";
const DEFAULT_DISK_PERCENT: u8 = 85;
const DISK_PERCENT_RANGE: std::ops::RangeInclusive<u8> = 50..=99;

pub struct CleanupParts {
    pub repo: Arc<dyn CleanupRepo>,
    pub audit: AuditLog,
    pub events: Arc<dyn EventBus>,
    pub data_dir: PathBuf,
}

impl std::fmt::Debug for CleanupParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CleanupParts")
    }
}

#[derive(Debug, Clone)]
pub struct CleanupService {
    pub(super) parts: Arc<CleanupParts>,
}

#[derive(Debug, Clone)]
pub struct CleanupInput {
    pub enabled: bool,
    pub schedule: String,
    pub timezone: String,
    pub scopes: Vec<CleanupScope>,
    pub disk_percent: u8,
    pub clean_when_full: bool,
}

#[derive(Debug, Clone)]
pub struct CleanupOverview {
    pub settings: CleanupSettings,
    pub disk: Option<DiskUsage>,
    pub runs: Vec<CleanupRunRecord>,
}

fn defaults() -> CleanupSettings {
    CleanupSettings {
        enabled: false,
        schedule: DEFAULT_SCHEDULE.to_owned(),
        timezone: schedule::UTC.to_owned(),
        scopes: vec![CleanupScope::Images, CleanupScope::BuildCache],
        disk_percent: DEFAULT_DISK_PERCENT,
        clean_when_full: false,
        next_run_at: OffsetDateTime::UNIX_EPOCH,
    }
}

fn chosen(scopes: &[CleanupScope]) -> AppResult<Vec<CleanupScope>> {
    if scopes.is_empty() {
        return Err(AppError::validation("CLEANUP_SCOPE_REQUIRED"));
    }
    Ok(CleanupScope::ALL
        .into_iter()
        .filter(|scope| scopes.contains(scope))
        .collect())
}

fn labels(scopes: &[CleanupScope]) -> Value {
    scopes.iter().map(|scope| scope.as_str()).collect()
}

fn validated(input: &CleanupInput) -> AppResult<CleanupSettings> {
    if !DISK_PERCENT_RANGE.contains(&input.disk_percent) {
        return Err(AppError::validation("CLEANUP_DISK_PERCENT_INVALID")
            .with_param("min", *DISK_PERCENT_RANGE.start())
            .with_param("max", *DISK_PERCENT_RANGE.end()));
    }
    let schedule = schedule::normalize(&input.schedule)?;
    let timezone = schedule::timezone(&input.timezone)?;
    Ok(CleanupSettings {
        enabled: input.enabled,
        next_run_at: schedule::next_after(&schedule, &timezone, OffsetDateTime::now_utc())?,
        schedule,
        timezone,
        scopes: chosen(&input.scopes)?,
        disk_percent: input.disk_percent,
        clean_when_full: input.clean_when_full,
    })
}

impl CleanupService {
    pub fn new(parts: CleanupParts) -> Self {
        Self {
            parts: Arc::new(parts),
        }
    }

    pub async fn overview(&self, principal: &Principal) -> AppResult<CleanupOverview> {
        principal.require_panel(Role::Owner)?;
        Ok(CleanupOverview {
            settings: self.settings().await?,
            disk: disk_usage(&self.parts.data_dir),
            runs: self.parts.repo.cleanups().await?,
        })
    }

    pub async fn configure(&self, actor: Actor<'_>, input: CleanupInput) -> AppResult<()> {
        actor.principal.require_panel(Role::Owner)?;
        let settings = validated(&input)?;
        self.parts
            .repo
            .save_cleanup_settings(settings.clone())
            .await?;
        let metadata = json!({
            "enabled": settings.enabled,
            "schedule": settings.schedule,
            "scopes": labels(&settings.scopes),
            "disk_percent": settings.disk_percent,
            "clean_when_full": settings.clean_when_full,
        });
        self.audit(actor, "cleanup.settings_changed", metadata)
            .await;
        Ok(())
    }

    pub async fn run_now(&self, actor: Actor<'_>, scopes: &[CleanupScope]) -> AppResult<()> {
        actor.principal.require_panel(Role::Owner)?;
        let scopes = chosen(scopes)?;
        if self.is_active().await? {
            return Err(AppError::conflict("CLEANUP_STILL_RUNNING"));
        }
        let metadata = json!({ "scopes": labels(&scopes) });
        self.enqueue(CleanupTrigger::Manual, scopes).await?;
        self.audit(actor, "cleanup.started", metadata).await;
        Ok(())
    }

    pub(super) async fn settings(&self) -> AppResult<CleanupSettings> {
        let saved = self.parts.repo.cleanup_settings().await?;
        Ok(saved.unwrap_or_else(defaults))
    }

    pub(super) async fn is_active(&self) -> AppResult<bool> {
        let runs = self.parts.repo.cleanups().await?;
        Ok(runs
            .iter()
            .any(|run| matches!(run.status, JobStatus::Queued | JobStatus::Running)))
    }

    pub(super) async fn enqueue(
        &self,
        trigger: CleanupTrigger,
        scopes: Vec<CleanupScope>,
    ) -> AppResult<()> {
        let id = Id::new();
        let job = NewJob {
            organization_id: None,
            kind: CLEANUP_JOB.to_owned(),
            queue: MAINTENANCE_QUEUE.to_owned(),
            group_key: Some(CLEANUP_JOB.to_owned()),
            payload: json!({ "run_id": id }),
        };
        let run = NewCleanupRun {
            id,
            trigger,
            scopes,
            job,
        };
        self.parts.repo.create_cleanup(run).await
    }

    async fn audit(&self, actor: Actor<'_>, action: &'static str, metadata: Value) {
        let record = AuditRecord {
            action,
            resource_type: "server",
            resource_id: None,
            metadata,
            ip_address: actor.ip_address,
        };
        self.parts.audit.record(actor.principal, record).await;
    }
}
