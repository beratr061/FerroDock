use fast_glob::glob_match;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_db::deployments::{DeployTrigger, DeploymentKind, DeploymentRecord};
use ferrodock_infra::git::validate_branch;
use serde_json::{Value, json};

use super::service::{DeploymentService, Trigger};
use super::watch::should_deploy;
use crate::audit::AuditRecord;

const SKIPPED_BY_PATHS: &str = "DEPLOYMENT_SKIPPED_PATHS";
const MIN_COMMIT_LEN: usize = 7;
const MAX_COMMIT_LEN: usize = 64;

#[derive(Debug, Clone, Copy)]
pub enum PushedRef<'a> {
    Branch(&'a str),
    Tag(&'a str),
}

#[derive(Debug)]
pub struct PushTrigger<'a> {
    pub organization_id: Id,
    pub application_id: Id,
    pub reference: PushedRef<'a>,
    pub commit: &'a str,
    pub changed_files: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushResult {
    Deployed(Id),
    Ignored(&'static str),
}

pub fn commit_sha(commit: &str) -> Option<String> {
    let plausible = (MIN_COMMIT_LEN..=MAX_COMMIT_LEN).contains(&commit.len())
        && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
    plausible.then(|| commit.to_ascii_lowercase())
}

fn mismatch(
    trigger: &DeployTrigger,
    reference: PushedRef<'_>,
    branch: Option<&str>,
) -> Option<&'static str> {
    let wanted = match (trigger, reference) {
        (DeployTrigger::Manual, _) => return Some("ignored_manual"),
        (DeployTrigger::Push, PushedRef::Branch(name)) => branch == Some(name),
        (DeployTrigger::Tag(pattern), PushedRef::Tag(name)) => {
            validate_branch(name).is_ok() && glob_match(pattern, name)
        }
        _ => false,
    };
    let reason = match reference {
        PushedRef::Branch(_) => "ignored_branch",
        PushedRef::Tag(_) => "ignored_tag",
    };
    (!wanted).then_some(reason)
}

fn branch_of(application: &ApplicationRecord) -> Option<&str> {
    match &application.source {
        SourceRecord::Git(git) => Some(&git.branch),
        SourceRecord::Image(_) | SourceRecord::Compose(_) => None,
    }
}

fn automatic(organization_id: Id, application: &ApplicationRecord) -> Trigger {
    Trigger {
        organization_id,
        created_by: None,
        application_id: application.id,
        server_id: application.server_id,
        commit: None,
        tag: None,
        rebuild: false,
    }
}

impl DeploymentService {
    pub async fn deploy_from_push(&self, push: PushTrigger<'_>) -> AppResult<PushResult> {
        let application = self
            .application_in(push.organization_id, push.application_id)
            .await?;
        let repo = &self.repos.deployments;
        let settings = repo.settings(push.application_id).await?;
        let branch = branch_of(&application);
        if let Some(reason) = mismatch(&settings.trigger, push.reference, branch) {
            return Ok(PushResult::Ignored(reason));
        }
        let commit = commit_sha(push.commit);
        if let Some(commit) = &commit
            && repo.is_active_commit(push.application_id, commit).await?
        {
            return Ok(PushResult::Ignored("ignored_duplicate"));
        }
        let mut trigger = automatic(push.organization_id, &application);
        trigger.commit = commit;
        let name = match push.reference {
            PushedRef::Branch(name) => name,
            PushedRef::Tag(name) => {
                trigger.tag = Some(name.to_owned());
                name
            }
        };
        let untagged = trigger.tag.is_none();
        if untagged && !should_deploy(&settings.watch_paths, push.changed_files.as_deref()) {
            let skipped = trigger.into_deployment(DeploymentKind::Deploy, None);
            let record = repo.record_skipped(skipped, SKIPPED_BY_PATHS).await?;
            self.announce(push.organization_id, &record);
            return Ok(PushResult::Ignored("ignored_paths"));
        }
        let details = json!({ "ref": name, "commit": push.commit });
        let record = self.queue_automatic(trigger, details).await?;
        Ok(PushResult::Deployed(record.id))
    }

    pub async fn deploy_image_update(
        &self,
        organization_id: Id,
        application: &ApplicationRecord,
    ) -> AppResult<PushResult> {
        let settings = self.repos.deployments.settings(application.id).await?;
        if settings.trigger == DeployTrigger::Manual {
            return Ok(PushResult::Ignored("ignored_manual"));
        }
        let trigger = automatic(organization_id, application);
        let record = self.queue_automatic(trigger, json!({})).await?;
        Ok(PushResult::Deployed(record.id))
    }

    pub async fn deploy_preview(
        &self,
        organization_id: Id,
        application: &ApplicationRecord,
        (number, commit): (i64, &str),
    ) -> AppResult<Id> {
        let mut trigger = automatic(organization_id, application);
        trigger.commit = commit_sha(commit);
        let details = json!({ "pull_request": number, "commit": commit });
        self.queue_automatic(trigger, details)
            .await
            .map(|record| record.id)
    }

    pub(super) async fn tag_to_redeploy(&self, application_id: Id) -> AppResult<Option<String>> {
        let repo = &self.repos.deployments;
        match repo.settings(application_id).await?.trigger {
            DeployTrigger::Tag(_) => repo.last_tag(application_id).await,
            DeployTrigger::Push | DeployTrigger::Manual => Ok(None),
        }
    }

    async fn application_in(&self, organization_id: Id, id: Id) -> AppResult<ApplicationRecord> {
        self.repos
            .applications
            .find(organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }

    async fn queue_automatic(
        &self,
        trigger: Trigger,
        mut metadata: Value,
    ) -> AppResult<DeploymentRecord> {
        let organization_id = trigger.organization_id;
        metadata["application_id"] = trigger.application_id.to_string().into();
        let record = self.queue(trigger, DeploymentKind::Deploy, None).await?;
        let entry = AuditRecord {
            action: "deployment.webhook",
            resource_type: "deployment",
            resource_id: Some(record.id),
            metadata,
            ip_address: None,
        };
        self.audit.system(organization_id, entry).await;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_pick_their_references() {
        let tag = DeployTrigger::Tag("v*".to_owned());
        let cases = [
            (&DeployTrigger::Push, PushedRef::Branch("main"), None),
            (
                &DeployTrigger::Push,
                PushedRef::Branch("dev"),
                Some("ignored_branch"),
            ),
            (
                &DeployTrigger::Push,
                PushedRef::Tag("v1"),
                Some("ignored_tag"),
            ),
            (&tag, PushedRef::Tag("v1.2.0"), None),
            (&tag, PushedRef::Tag("nightly"), Some("ignored_tag")),
            (&tag, PushedRef::Tag("v1 --x"), Some("ignored_tag")),
            (&tag, PushedRef::Branch("main"), Some("ignored_branch")),
            (
                &DeployTrigger::Manual,
                PushedRef::Branch("main"),
                Some("ignored_manual"),
            ),
        ];
        for (trigger, reference, expected) in cases {
            assert_eq!(mismatch(trigger, reference, Some("main")), expected);
        }
    }
}
