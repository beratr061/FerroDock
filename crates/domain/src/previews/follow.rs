use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{
    ApplicationFields, ApplicationRecord, GitSourceRecord, NewApplication, SourceRecord,
};
use ferrodock_db::previews::{PreviewRecord, PreviewRequest, PreviewSettings};
use ferrodock_infra::git::validate_branch;

use super::naming::{host, preview_name, preview_slug};
use super::service::PreviewService;
use super::settings::is_connected;
use crate::deployments::{PushResult, commit_sha};
use crate::domains::PreviewAddress;
use crate::webhooks::{PullRequest, asks_to_skip};

const MAX_TITLE_CHARS: usize = 300;
const MAX_URL_LEN: usize = 1000;
const REMOVED: &str = "preview_removed";
const DISABLED: &str = "ignored_previews_off";
const UNLABELLED: &str = "ignored_label";

struct Target<'a> {
    parent: &'a ApplicationRecord,
    git: &'a GitSourceRecord,
    settings: PreviewSettings,
}

fn details_of(request: &PullRequest) -> Option<PreviewRequest> {
    validate_branch(&request.branch).ok()?;
    let linkable = request.web_url.starts_with("https://") && request.web_url.len() <= MAX_URL_LEN;
    if !linkable || request.number <= 0 {
        return None;
    }
    Some(PreviewRequest {
        number: request.number,
        title: request.title.chars().take(MAX_TITLE_CHARS).collect(),
        web_url: request.web_url.clone(),
        commit_sha: commit_sha(&request.commit)?,
    })
}

fn refusal(target: &Target<'_>, request: &PullRequest) -> Option<&'static str> {
    let label = target.settings.required_label.as_ref();
    if !target.settings.enabled {
        Some(DISABLED)
    } else if request.from_fork {
        Some("ignored_fork")
    } else if request.target_branch != target.git.branch {
        Some("ignored_branch")
    } else if label.is_some_and(|label| !request.labels.contains(label)) {
        Some(UNLABELLED)
    } else {
        None
    }
}

impl Target<'_> {
    fn fields(&self, request: &PullRequest) -> ApplicationFields {
        ApplicationFields {
            name: preview_name(&self.parent.name, request.number),
            description: String::new(),
            source: SourceRecord::Git(GitSourceRecord {
                branch: request.branch.clone(),
                ..self.git.clone()
            }),
            deploy_key: self.parent.deploy_key.clone(),
            strategy: self.parent.strategy.clone(),
        }
    }

    fn address(&self, number: i64) -> PreviewAddress {
        let pattern = self.settings.host_pattern.as_deref();
        PreviewAddress {
            host: pattern.map(|pattern| host(pattern, &self.parent.slug, number)),
            container_port: self.settings.container_port,
            service: self.settings.service.clone(),
            https: self.settings.https,
        }
    }
}

impl PreviewService {
    pub async fn follow(
        &self,
        (organization_id, parent_id): (Id, Id),
        request: &PullRequest,
    ) -> AppResult<PushResult> {
        let parent = self.find(organization_id, parent_id).await?;
        let previews = self.parts.previews.previews(parent_id).await?;
        let current = previews
            .iter()
            .find(|preview| preview.number == request.number);
        if !request.open {
            return self
                .discard(organization_id, current, "ignored_event")
                .await;
        }
        let settings = self.parts.previews.preview_settings(parent_id).await?;
        let (Some(settings), SourceRecord::Git(git), true) =
            (settings, &parent.source, is_connected(&parent))
        else {
            return Ok(PushResult::Ignored(DISABLED));
        };
        let target = Target {
            parent: &parent,
            git,
            settings,
        };
        if let Some(reason) = refusal(&target, request) {
            let unlabelled = current.filter(|_| reason == UNLABELLED);
            return self.discard(organization_id, unlabelled, reason).await;
        }
        let full = previews.len() >= usize::from(target.settings.max_previews);
        match current {
            None if !request.may_start => Ok(PushResult::Ignored("ignored_event")),
            None if full => Ok(PushResult::Ignored("ignored_preview_limit")),
            _ => {
                self.launch(organization_id, &target, (current, request))
                    .await
            }
        }
    }

    async fn launch(
        &self,
        organization_id: Id,
        target: &Target<'_>,
        (current, request): (Option<&PreviewRecord>, &PullRequest),
    ) -> AppResult<PushResult> {
        let details =
            details_of(request).ok_or_else(|| AppError::validation("WEBHOOK_PAYLOAD_INVALID"))?;
        let unchanged =
            |preview: &PreviewRecord| !preview.removing && preview.commit_sha == details.commit_sha;
        if current.is_some_and(unchanged) {
            return Ok(PushResult::Ignored("ignored_duplicate"));
        }
        if self.is_skipped(target.git, &details.commit_sha).await {
            return Ok(PushResult::Ignored("ignored_skip_ci"));
        }
        let fields = target.fields(request);
        let id = match current {
            Some(preview) => {
                self.refresh(preview.application_id, fields, details)
                    .await?
            }
            None => self.create(target.parent, fields, details).await?,
        };
        let queued = self.deploy((organization_id, id), target, request).await;
        if queued.is_err() && current.is_none() {
            self.parts.applications.delete(id).await?;
        }
        queued
    }

    async fn is_skipped(&self, git: &GitSourceRecord, commit: &str) -> bool {
        let Some(connection) = git.connection_id else {
            return false;
        };
        let connections = &self.parts.remover.reporter.connections;
        match connections
            .commit_message(connection, &git.url, commit)
            .await
        {
            Ok(message) => asks_to_skip(&message),
            Err(error) => {
                tracing::warn!(code = error.code(), "commit message not read");
                false
            }
        }
    }

    async fn deploy(
        &self,
        (organization_id, id): (Id, Id),
        target: &Target<'_>,
        request: &PullRequest,
    ) -> AppResult<PushResult> {
        let application = self.find(organization_id, id).await?;
        self.parts
            .domains
            .assign_preview(&application, target.address(request.number))
            .await?;
        let revision = (request.number, request.commit.as_str());
        self.parts
            .deployments
            .deploy_preview(organization_id, &application, revision)
            .await
            .map(PushResult::Deployed)
    }

    async fn refresh(
        &self,
        id: Id,
        fields: ApplicationFields,
        details: PreviewRequest,
    ) -> AppResult<Id> {
        self.parts.previews.refresh_preview(id, details).await?;
        self.parts.applications.update(id, fields).await?;
        Ok(id)
    }

    async fn create(
        &self,
        parent: &ApplicationRecord,
        fields: ApplicationFields,
        details: PreviewRequest,
    ) -> AppResult<Id> {
        let application = NewApplication {
            id: Id::new(),
            environment_id: parent.environment_id,
            server_id: parent.server_id,
            slug: preview_slug(&parent.slug, details.number),
            fields,
        };
        let id = application.id;
        self.parts
            .previews
            .create_preview(parent.id, application, details)
            .await?;
        Ok(id)
    }

    async fn discard(
        &self,
        organization_id: Id,
        preview: Option<&PreviewRecord>,
        otherwise: &'static str,
    ) -> AppResult<PushResult> {
        let Some(preview) = preview.filter(|preview| !preview.removing) else {
            return Ok(PushResult::Ignored(otherwise));
        };
        let application = self.find(organization_id, preview.application_id).await?;
        self.parts
            .remover
            .schedule(organization_id, &application)
            .await?;
        Ok(PushResult::Ignored(REMOVED))
    }
}
