use std::collections::HashMap;
use std::time::Duration;

use ferrodock_core::events::DomainEvent;
use ferrodock_core::notice::{Notice, NoticeField};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::monitoring::Reading;
use ferrodock_db::servers::{ServerRecord, ServerStatus};
use ferrodock_infra::host_metrics::{HostSnapshot, panel_snapshot, remote_snapshot};
use futures_util::future::join_all;
use time::OffsetDateTime;

use super::service::MonitoringService;
use super::tracker::{Strain, Tracker};

const SURVEY_TIMEOUT: Duration = Duration::from_secs(15);
const REMIND_EVERY: Duration = Duration::from_hours(6);
const KEPT_FOR: time::Duration = time::Duration::hours(24);

pub type Trackers = HashMap<Option<Id>, Tracker>;

impl MonitoringService {
    pub async fn sample(&self, trackers: &mut Trackers, at: OffsetDateTime) -> AppResult<()> {
        let servers = self.parts.servers.watched_servers().await?;
        let targets: Vec<Option<ServerRecord>> = servers
            .into_iter()
            .filter(|server| server.status == ServerStatus::Ready)
            .map(Some)
            .chain([None])
            .collect();
        trackers.retain(|id, _| {
            let known = targets
                .iter()
                .flatten()
                .any(|server| Some(server.id) == *id);
            id.is_none() || known
        });
        let sampled = targets.into_iter().map(|server| {
            let tracker = trackers
                .remove(&server.as_ref().map(|server| server.id))
                .unwrap_or_default();
            self.sample_one(server, tracker, at)
        });
        let sampled = join_all(sampled).await;
        trackers.extend(sampled.into_iter().flatten());
        Ok(())
    }

    pub async fn forget_old(&self, now: OffsetDateTime) -> AppResult<()> {
        self.parts.repo.forget_readings(now - KEPT_FOR).await
    }

    async fn sample_one(
        &self,
        server: Option<ServerRecord>,
        mut tracker: Tracker,
        at: OffsetDateTime,
    ) -> Option<(Option<Id>, Tracker)> {
        let id = server.as_ref().map(|server| server.id);
        match self.follow(server.as_ref(), &mut tracker, at).await {
            Ok(followed) => followed.then_some((id, tracker)),
            Err(error) => {
                tracing::debug!(code = error.code(), "server not measured");
                None
            }
        }
    }

    async fn follow(
        &self,
        server: Option<&ServerRecord>,
        tracker: &mut Tracker,
        at: OffsetDateTime,
    ) -> AppResult<bool> {
        let settings = self.settings(server.map(|server| server.id)).await?;
        if !settings.enabled {
            return Ok(false);
        }
        let Some(snapshot) = self.survey(server).await? else {
            return Ok(false);
        };
        if let Some(reading) = tracker.observe(at, snapshot) {
            self.keep(server, reading, tracker.strains(&settings))
                .await?;
        }
        Ok(true)
    }

    pub async fn keep(
        &self,
        server: Option<&ServerRecord>,
        reading: Reading,
        strains: Vec<Strain>,
    ) -> AppResult<()> {
        let id = server.map(|server| server.id);
        self.parts.repo.record_reading(id, reading).await?;
        for strain in strains {
            self.warn(server, strain);
        }
        Ok(())
    }

    async fn survey(&self, server: Option<&ServerRecord>) -> AppResult<Option<HostSnapshot>> {
        let Some(server) = server else {
            return Ok(panel_snapshot(&self.parts.data_dir).await);
        };
        let reading = async {
            let host = self.parts.fleet.ssh(server).await?;
            remote_snapshot(&host).await
        };
        tokio::time::timeout(SURVEY_TIMEOUT, reading)
            .await
            .map_err(|_| AppError::validation("SERVER_UNREACHABLE"))?
    }

    fn warn(&self, server: Option<&ServerRecord>, strain: Strain) {
        let place = server.map_or_else(|| "panel".to_owned(), |server| server.id.to_string());
        let name = server.map(|server| server.name.clone()).unwrap_or_default();
        let organization_id = server.map(|server| server.organization_id);
        let notice = Notice::new(strain.kind, organization_id, name)
            .detail(NoticeField::Usage, format!("{}%", strain.percent))
            .link(format!("/servers/{place}?tab=usage"))
            .at_most_every(REMIND_EVERY, place);
        self.parts.events.publish(DomainEvent::Notice(notice));
    }
}
