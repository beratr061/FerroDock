use std::sync::Arc;

use ferrodock_core::crypto::hex;
use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::deployments::{DeploymentRepos, DeploymentService};
use ferrodock_domain::webhooks::{Delivery, WebhookService};
use ferrodock_infra::deploy_log::DeployLogs;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::common;

pub fn deployment_service(store: &Arc<PgStore>) -> DeploymentService {
    let repos = DeploymentRepos {
        deployments: store.clone(),
        applications: store.clone(),
        jobs: store.clone(),
    };
    let logs = DeployLogs::new(std::env::temp_dir().join(format!("fd-test-{}", Id::new())));
    DeploymentService::new(
        repos,
        logs,
        AuditLog::new(store.clone()),
        ferrodock_infra::realtime::Hub::new(),
    )
}

pub fn webhook_service(store: &Arc<PgStore>) -> AppResult<WebhookService> {
    Ok(WebhookService::new(
        (store.clone(), store.clone()),
        deployment_service(store),
        common::secrets()?,
        AuditLog::new(store.clone()),
    ))
}

pub fn signature(secret: &str, body: &[u8]) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(body);
    format!("sha256={}", hex(&mac.finalize().into_bytes()))
}

pub fn signed<'a>(event: &'a str, header: &'a str, body: &'a [u8]) -> Delivery<'a> {
    Delivery {
        event: Some(event),
        hub_signature: Some(header),
        body,
        ..Delivery::default()
    }
}
