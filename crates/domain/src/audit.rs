use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::AuditRepo;
use ferrodock_db::records::NewAuditEntry;
pub use ferrodock_db::records::{AuditEntryRecord, AuditQuery};
use serde_json::Value;

use crate::auth::{Principal, Role};

const MAX_PAGE: u16 = 100;

#[derive(Debug, Clone, Copy)]
pub struct Actor<'a> {
    pub principal: &'a Principal,
    pub ip_address: Option<&'a str>,
}

#[derive(Debug)]
pub struct AuditRecord<'a> {
    pub action: &'static str,
    pub resource_type: &'static str,
    pub resource_id: Option<Id>,
    pub metadata: Value,
    pub ip_address: Option<&'a str>,
}

#[derive(Clone)]
pub struct AuditLog {
    repo: Arc<dyn AuditRepo>,
}

impl std::fmt::Debug for AuditLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AuditLog")
    }
}

impl AuditLog {
    pub fn new(repo: Arc<dyn AuditRepo>) -> Self {
        Self { repo }
    }

    pub async fn change(
        &self,
        actor: Actor<'_>,
        action: &'static str,
        resource_id: Id,
        metadata: Value,
    ) {
        let resource_type = action.split_once('.').map_or(action, |(kind, _)| kind);
        let record = AuditRecord {
            action,
            resource_type,
            resource_id: Some(resource_id),
            metadata,
            ip_address: actor.ip_address,
        };
        self.record(actor.principal, record).await;
    }

    pub async fn list(
        &self,
        principal: &Principal,
        query: AuditQuery,
    ) -> AppResult<(Vec<AuditEntryRecord>, bool)> {
        principal.require(Role::Admin)?;
        let page = usize::from(query.limit.clamp(1, MAX_PAGE));
        let query = AuditQuery {
            limit: query.limit.clamp(1, MAX_PAGE) + 1,
            ..query
        };
        let mut entries = self.repo.list(principal.organization_id, query).await?;
        let more = entries.len() > page;
        entries.truncate(page);
        Ok((entries, more))
    }

    pub async fn record(&self, principal: &Principal, record: AuditRecord<'_>) {
        self.write(principal.organization_id, Some(principal.user_id), record)
            .await;
    }

    pub async fn system(&self, organization_id: Id, record: AuditRecord<'_>) {
        self.write(organization_id, None, record).await;
    }

    async fn write(&self, organization_id: Id, actor_id: Option<Id>, record: AuditRecord<'_>) {
        let entry = NewAuditEntry {
            organization_id: Some(organization_id),
            actor_id,
            action: record.action,
            resource_type: record.resource_type,
            resource_id: record.resource_id,
            metadata: record.metadata,
            ip_address: record.ip_address.map(str::to_owned),
        };
        if let Err(error) = self.repo.record(entry).await {
            tracing::warn!(
                code = error.code(),
                action = record.action,
                "audit write failed"
            );
        }
    }
}
