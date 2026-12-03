use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::events::EventBus;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::monitoring::{MonitoringSettings, Reading};
use ferrodock_db::{MonitoringRepo, ServerRepo};
use ferrodock_infra::docker::ContainerStats;
use serde_json::json;
use time::{Duration, OffsetDateTime};

use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::servers::Fleet;

const LIMIT_RANGE: std::ops::RangeInclusive<u8> = 50..=99;
const DEFAULT_LIMIT: u8 = 90;

pub struct MonitoringParts {
    pub repo: Arc<dyn MonitoringRepo>,
    pub servers: Arc<dyn ServerRepo>,
    pub fleet: Fleet,
    pub audit: AuditLog,
    pub events: Arc<dyn EventBus>,
    pub data_dir: PathBuf,
}

impl std::fmt::Debug for MonitoringParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MonitoringParts")
    }
}

#[derive(Debug, Clone)]
pub struct MonitoringService {
    pub(super) parts: Arc<MonitoringParts>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Hour,
    SixHours,
    Day,
}

impl Span {
    fn length(self) -> Duration {
        match self {
            Self::Hour => Duration::hours(1),
            Self::SixHours => Duration::hours(6),
            Self::Day => Duration::hours(24),
        }
    }

    pub fn step(self) -> Duration {
        match self {
            Self::Hour => Duration::minutes(1),
            Self::SixHours => Duration::minutes(2),
            Self::Day => Duration::minutes(5),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitoring {
    pub settings: MonitoringSettings,
    pub readings: Vec<Reading>,
}

fn defaults(server_id: Option<Id>) -> MonitoringSettings {
    MonitoringSettings {
        enabled: true,
        cpu_percent: Some(DEFAULT_LIMIT),
        memory_percent: Some(DEFAULT_LIMIT),
        disk_percent: server_id.map(|_| DEFAULT_LIMIT),
    }
}

fn validated(
    server_id: Option<Id>,
    mut settings: MonitoringSettings,
) -> AppResult<MonitoringSettings> {
    if server_id.is_none() {
        settings.disk_percent = None;
    }
    let limits = [
        settings.cpu_percent,
        settings.memory_percent,
        settings.disk_percent,
    ];
    if limits
        .into_iter()
        .flatten()
        .all(|limit| LIMIT_RANGE.contains(&limit))
    {
        return Ok(settings);
    }
    Err(AppError::validation("MONITORING_LIMIT_INVALID")
        .with_param("min", *LIMIT_RANGE.start())
        .with_param("max", *LIMIT_RANGE.end()))
}

impl MonitoringService {
    pub fn new(parts: MonitoringParts) -> Self {
        Self {
            parts: Arc::new(parts),
        }
    }

    pub async fn overview(
        &self,
        principal: &Principal,
        server_id: Option<Id>,
        span: Span,
    ) -> AppResult<Monitoring> {
        principal.require(Role::Developer)?;
        self.require_owned(principal, server_id).await?;
        let since = OffsetDateTime::now_utc() - span.length();
        Ok(Monitoring {
            settings: self.settings(server_id).await?,
            readings: self
                .parts
                .repo
                .readings(server_id, since, span.step())
                .await?,
        })
    }

    pub async fn configure(
        &self,
        actor: Actor<'_>,
        server_id: Option<Id>,
        settings: MonitoringSettings,
    ) -> AppResult<()> {
        actor.principal.require(Role::Owner)?;
        self.require_owned(actor.principal, server_id).await?;
        let settings = validated(server_id, settings)?;
        let metadata = json!({
            "panel": server_id.is_none(),
            "enabled": settings.enabled,
            "cpu_percent": settings.cpu_percent,
            "memory_percent": settings.memory_percent,
            "disk_percent": settings.disk_percent,
        });
        self.parts
            .repo
            .save_monitoring_settings(server_id, settings)
            .await?;
        let id = server_id.unwrap_or(actor.principal.organization_id);
        self.parts
            .audit
            .change(actor, "server.monitoring_changed", id, metadata)
            .await;
        Ok(())
    }

    pub async fn container_stats(
        &self,
        principal: &Principal,
        server_id: Option<Id>,
    ) -> AppResult<Vec<ContainerStats>> {
        principal.require(Role::Admin)?;
        let fleet = &self.parts.fleet;
        let host = fleet
            .owned_host(principal.organization_id, server_id)
            .await?;
        let running = host.docker.list_containers(false).await?;
        let named = running
            .into_iter()
            .map(|container| (container.id, container.name));
        Ok(host.docker.container_stats(named).await)
    }

    pub(super) async fn settings(&self, server_id: Option<Id>) -> AppResult<MonitoringSettings> {
        let saved = self.parts.repo.monitoring_settings(server_id).await?;
        Ok(saved.unwrap_or_else(|| defaults(server_id)))
    }

    async fn require_owned(&self, principal: &Principal, server_id: Option<Id>) -> AppResult<()> {
        let Some(id) = server_id else {
            return principal.require_panel(Role::Viewer);
        };
        let server = self.parts.servers.server(id).await?;
        server
            .filter(|server| server.organization_id == principal.organization_id)
            .map(|_| ())
            .ok_or_else(|| AppError::not_found("SERVER_NOT_FOUND"))
    }
}
