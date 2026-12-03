use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::deployments::DeploymentKind;
use serde_json::{Value, json};

use super::service::{DeploymentService, Trigger};
use super::watch::should_deploy;
use crate::audit::AuditRecord;

const SKIPPED_BY_PATHS: &str = "DEPLOYMENT_SKIPPED_PATHS";
const MIN_COMMIT_LEN: usize = 7;
const MAX_COMMIT_LEN: usize = 64;

#[derive(Debug)]
pub struct PushTrigger<'a> {
    pub organization_id: Id,
    pub application_id: Id,
    pub branch: &'a str,
    pub commit: &'a str,
    pub changed_files: Option<Vec<String>>,
}

#[derive(Debug)]
pub enum PushResult {
    Deployed(Id),
    AlreadyActive,
    PathsUnchanged,
}

fn commit_sha(commit: &str) -> Option<String> {
    let plausible = (MIN_COMMIT_LEN..=MAX_COMMIT_LEN).contains(&commit.len())
        && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
    plausible.then(|| commit.to_ascii_lowercase())
}

impl DeploymentService {
    pub async fn deploy_from_push(&self, push: PushTrigger<'_>) -> AppResult<PushResult> {
        let commit = commit_sha(push.commit);
        let repo = &self.repos.deployments;
        if let Some(commit) = &commit
            && repo.is_active_commit(push.application_id, commit).await?
        {
            return Ok(PushResult::AlreadyActive);
        }
        let application = self
            .repos
            .applications
            .find(push.organization_id, push.application_id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))?;
        let trigger = Trigger {
            organization_id: push.organization_id,
            created_by: None,
            application_id: push.application_id,
            server_id: application.server_id,
            commit,
            rebuild: false,
        };
        let settings = repo.settings(push.application_id).await?;
        if !should_deploy(&settings.watch_paths, push.changed_files.as_deref()) {
            let skipped = trigger.into_deployment(DeploymentKind::Deploy, None);
            let record = repo.record_skipped(skipped, SKIPPED_BY_PATHS).await?;
            self.announce(push.organization_id, &record);
            return Ok(PushResult::PathsUnchanged);
        }
        let record = self.queue(trigger, DeploymentKind::Deploy, None).await?;
        let metadata = json!({
            "application_id": push.application_id,
            "branch": push.branch,
            "commit": push.commit,
        });
        self.audit_push(push.organization_id, record.id, metadata)
            .await;
        Ok(PushResult::Deployed(record.id))
    }

    async fn audit_push(&self, organization_id: Id, deployment_id: Id, metadata: Value) {
        let entry = AuditRecord {
            action: "deployment.webhook",
            resource_type: "deployment",
            resource_id: Some(deployment_id),
            metadata,
            ip_address: None,
        };
        self.audit.system(organization_id, entry).await;
    }
}
