use ferrodock_core::{AppResult, Id};
use ferrodock_db::domains::DomainRecord;
use serde_json::json;

use super::service::DomainService;
use crate::audit::Actor;
use crate::auth::Role;

impl DomainService {
    pub(super) async fn release_maintenance_page(&self, server_id: Option<Id>) -> AppResult<()> {
        if !self.domains.in_maintenance(server_id).await? {
            let host = self.fleet.host(server_id).await?;
            host.docker.stop_maintenance_page().await;
        }
        Ok(())
    }

    pub async fn set_maintenance(
        &self,
        actor: Actor<'_>,
        (application_id, id): (Id, Id),
        on: bool,
    ) -> AppResult<DomainRecord> {
        actor.principal.require(Role::Developer)?;
        let application = self.owned(actor.principal, application_id).await?;
        self.find(application_id, id).await?;
        if on {
            let host = self.fleet.host(application.server_id).await?;
            host.docker.start_maintenance_page().await?;
        }
        self.domains.set_maintenance(application_id, id, on).await?;
        self.sync(&application).await?;
        self.release_maintenance_page(application.server_id).await?;
        let record = self.find(application_id, id).await?;
        let metadata = json!({ "application_id": application_id, "host": record.host, "on": on });
        self.audit
            .change(actor, "domain.maintenance_changed", id, metadata)
            .await;
        Ok(record)
    }
}
