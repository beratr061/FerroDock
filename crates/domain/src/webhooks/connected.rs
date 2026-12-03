use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::GitConnectionRepo;

use super::delivery::{Delivery, Event};
use super::service::{Outcome, WebhookService, rejected};
use crate::git_connections::{GitConnections, repository_at, same_repository};
use crate::previews::PreviewService;

#[derive(Debug)]
pub struct ConnectedOutcome {
    pub application_id: Id,
    pub outcome: Outcome,
}

#[derive(Clone)]
pub struct ConnectedWebhooks {
    repo: Arc<dyn GitConnectionRepo>,
    connections: GitConnections,
    webhooks: WebhookService,
    previews: PreviewService,
}

impl std::fmt::Debug for ConnectedWebhooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConnectedWebhooks")
    }
}

fn unreadable() -> AppError {
    AppError::validation("WEBHOOK_PAYLOAD_INVALID")
}

fn failed(application_id: Id, error: &AppError) -> Outcome {
    tracing::warn!(code = error.code(), %application_id, "repository event not handled");
    Outcome::Ignored(error.code())
}

impl ConnectedWebhooks {
    pub fn new(
        repo: Arc<dyn GitConnectionRepo>,
        connections: GitConnections,
        webhooks: WebhookService,
        previews: PreviewService,
    ) -> Self {
        Self {
            repo,
            connections,
            webhooks,
            previews,
        }
    }

    pub async fn receive(
        &self,
        connection_id: Id,
        delivery: Delivery<'_>,
    ) -> AppResult<Vec<ConnectedOutcome>> {
        let secret = self.connections.webhook_secret(connection_id).await?;
        let trusted = secret.is_some_and(|secret| delivery.is_signed_with(&secret));
        if !trusted {
            return Err(rejected());
        }
        self.repo.record_connection_delivery(connection_id).await?;
        if matches!(delivery.event(), Event::Ping | Event::Other) {
            return Ok(Vec::new());
        }
        let connection = self.connections.open(connection_id).await?;
        let repository = delivery.repository().ok_or_else(unreadable)?;
        let mut outcomes = Vec::new();
        for application in self.repo.connected_applications(connection_id).await? {
            let path = repository_at(&connection.account.base_url, &application.git_url);
            if !path.is_some_and(|path| same_repository(path, &repository)) {
                continue;
            }
            let application_id = application.application_id;
            let outcome = self
                .act(connection.organization_id, application_id, &delivery)
                .await
                .unwrap_or_else(|error| failed(application_id, &error));
            outcomes.push(ConnectedOutcome {
                application_id,
                outcome,
            });
        }
        Ok(outcomes)
    }

    async fn act(
        &self,
        organization_id: Id,
        application_id: Id,
        delivery: &Delivery<'_>,
    ) -> AppResult<Outcome> {
        if delivery.event() == Event::Push {
            return self
                .webhooks
                .act(organization_id, application_id, delivery)
                .await;
        }
        let request = delivery.pull_request().ok_or_else(unreadable)?;
        self.previews
            .follow((organization_id, application_id), &request)
            .await
            .map(Outcome::from)
    }
}
