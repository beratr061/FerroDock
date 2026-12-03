use std::collections::VecDeque;

use ferrodock_core::{AppResult, Id};
use ferrodock_infra::docker::application_key;
use ferrodock_infra::proxy::{AccessEntry, parse_access, router_prefix};
use futures_util::StreamExt;
use serde_json::json;

use super::service::DomainService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};

const SEARCHED_LINES: u32 = 20_000;
const SHOWN_ENTRIES: usize = 200;
const SLOW_SHARE: usize = 95;

#[derive(Debug, Clone, Default)]
pub struct RequestFilter {
    pub status_class: Option<u16>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusCounts {
    pub successful: u32,
    pub redirected: u32,
    pub refused: u32,
    pub failed: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestLog {
    pub enabled: bool,
    pub counts: StatusCounts,
    pub typical_ms: Option<u64>,
    pub slow_ms: Option<u64>,
    pub entries: Vec<AccessEntry>,
}

#[derive(Default)]
struct Digest {
    counts: StatusCounts,
    durations: Vec<u64>,
    shown: VecDeque<AccessEntry>,
}

impl RequestFilter {
    fn accepts(&self, entry: &AccessEntry) -> bool {
        let class = self
            .status_class
            .is_none_or(|class| entry.status / 100 == class);
        let text = self.text.as_deref().is_none_or(|text| {
            entry.path.contains(text) || entry.host.contains(text) || entry.client.contains(text)
        });
        class && text
    }
}

impl StatusCounts {
    fn add(&mut self, status: u16) {
        let counter = match status {
            ..300 => &mut self.successful,
            300..400 => &mut self.redirected,
            400..500 => &mut self.refused,
            500.. => &mut self.failed,
        };
        *counter += 1;
    }
}

impl Digest {
    fn add(&mut self, entry: AccessEntry, filter: &RequestFilter) {
        self.counts.add(entry.status);
        self.durations.push(entry.duration_ms);
        if !filter.accepts(&entry) {
            return;
        }
        if self.shown.len() == SHOWN_ENTRIES {
            self.shown.pop_front();
        }
        self.shown.push_back(entry);
    }

    fn finish(mut self, enabled: bool) -> RequestLog {
        self.durations.sort_unstable();
        let at_share = |share: usize| {
            let position = (self.durations.len() * share).div_ceil(100);
            self.durations.get(position.checked_sub(1)?).copied()
        };
        RequestLog {
            enabled,
            typical_ms: at_share(50),
            slow_ms: at_share(SLOW_SHARE),
            counts: self.counts,
            entries: self.shown.into_iter().rev().collect(),
        }
    }
}

impl DomainService {
    pub async fn requests(
        &self,
        principal: &Principal,
        application_id: Id,
        filter: &RequestFilter,
    ) -> AppResult<RequestLog> {
        principal.require(Role::Developer)?;
        let application = self.owned(principal, application_id).await?;
        let mut digest = Digest::default();
        if application.request_log {
            let host = self.fleet.host(application.server_id).await?;
            let prefix = router_prefix(&application_key(application_id));
            if let Some(mut lines) = host.docker.proxy_logs(SEARCHED_LINES).await? {
                while let Some(line) = lines.next().await {
                    if let Some(entry) = parse_access(&line?.text, &prefix) {
                        digest.add(entry, filter);
                    }
                }
            }
        }
        Ok(digest.finish(application.request_log))
    }

    pub async fn set_request_log(
        &self,
        actor: Actor<'_>,
        application_id: Id,
        enabled: bool,
    ) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        self.owned(actor.principal, application_id).await?;
        self.applications
            .set_request_log(application_id, enabled)
            .await?;
        let application = self.owned(actor.principal, application_id).await?;
        self.sync(&application).await?;
        let metadata = json!({ "enabled": enabled });
        self.audit
            .change(
                actor,
                "application.request_log_changed",
                application_id,
                metadata,
            )
            .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use super::*;

    fn entry(status: u16, path: &str, duration_ms: u64) -> AccessEntry {
        AccessEntry {
            at: OffsetDateTime::UNIX_EPOCH,
            method: "GET".to_owned(),
            host: "app.example.com".to_owned(),
            path: path.to_owned(),
            status,
            duration_ms,
            size_bytes: 1,
            client: "203.0.113.7".to_owned(),
        }
    }

    #[test]
    fn filters_narrow_the_list_but_not_the_totals() {
        let filter = RequestFilter {
            status_class: Some(5),
            text: Some("/pay".to_owned()),
        };
        let mut digest = Digest::default();
        for seen in [
            entry(200, "/", 10),
            entry(301, "/old", 20),
            entry(404, "/pay", 30),
            entry(502, "/pay/1", 4000),
            entry(500, "/other", 50),
            entry(503, "/pay/2", 60),
        ] {
            digest.add(seen, &filter);
        }
        let log = digest.finish(true);
        let expected = StatusCounts {
            successful: 1,
            redirected: 1,
            refused: 1,
            failed: 3,
        };
        assert_eq!(log.counts, expected);
        assert_eq!((log.typical_ms, log.slow_ms), (Some(30), Some(4000)));
        let paths: Vec<&str> = log
            .entries
            .iter()
            .map(|entry| entry.path.as_str())
            .collect();
        assert_eq!(paths, ["/pay/2", "/pay/1"]);
        assert_eq!(Digest::default().finish(false), RequestLog::default());
    }
}
