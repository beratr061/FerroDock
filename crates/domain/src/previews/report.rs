use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_db::previews::PreviewRecord;
use ferrodock_db::{DomainRepo, PreviewRepo};
use ferrodock_infra::git_hosts::{CommitState, CommitStatus, HostAccount, PullRequestComment};

use super::service::address_of;
use crate::git_connections::GitConnections;

const SHORT_COMMIT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewState {
    Building,
    Ready,
    Failed,
    Removed,
}

#[derive(Clone)]
pub struct PreviewReporter {
    pub previews: Arc<dyn PreviewRepo>,
    pub domains: Arc<dyn DomainRepo>,
    pub connections: GitConnections,
}

impl std::fmt::Debug for PreviewReporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreviewReporter")
    }
}

impl PreviewState {
    fn headline(self) -> &'static str {
        match self {
            Self::Building => "Preview is being deployed",
            Self::Ready => "Preview is ready",
            Self::Failed => "Preview deployment failed",
            Self::Removed => "Preview was removed",
        }
    }

    fn commit_state(self) -> Option<CommitState> {
        match self {
            Self::Building => Some(CommitState::Pending),
            Self::Ready => Some(CommitState::Success),
            Self::Failed => Some(CommitState::Failure),
            Self::Removed => None,
        }
    }
}

fn escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut escaped, character| {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(character);
        escaped
    })
}

fn comment(
    name: &str,
    commit: &str,
    state: PreviewState,
    links: &[(&str, Option<&str>)],
) -> String {
    let short: String = commit.chars().take(SHORT_COMMIT).collect();
    let heading = format!("**{}**: {}", escaped(name), state.headline());
    let mut body = vec![heading, String::new(), format!("- Commit: `{short}`")];
    for (label, link) in links {
        body.extend(link.map(|link| format!("- {label}: {link}")));
    }
    body.join("\n")
}

impl PreviewReporter {
    pub async fn report(&self, application: &ApplicationRecord, state: PreviewState) {
        if application.preview_of.is_none() {
            return;
        }
        let found = self.previews.preview(application.id).await;
        let Some(preview) = found.ok().flatten().filter(|preview| !preview.removing) else {
            return;
        };
        let domains = self.domains.list(application.id).await.unwrap_or_default();
        let address = domains.first().map(address_of);
        self.announce(application, &preview, (state, address.as_deref()))
            .await;
    }

    pub(super) async fn announce(
        &self,
        application: &ApplicationRecord,
        preview: &PreviewRecord,
        outcome: (PreviewState, Option<&str>),
    ) {
        if let Err(error) = self.publish(application, preview, outcome).await {
            tracing::warn!(code = error.code(), application = %application.id, "pull request not updated");
        }
    }

    fn panel_page(&self, application: &ApplicationRecord, state: PreviewState) -> Option<String> {
        let panel = self.connections.public_url.as_deref()?;
        let page = format!(
            "{}/applications/{}",
            panel.trim_end_matches('/'),
            application.id
        );
        (state != PreviewState::Removed).then_some(page)
    }

    async fn publish(
        &self,
        application: &ApplicationRecord,
        preview: &PreviewRecord,
        (state, address): (PreviewState, Option<&str>),
    ) -> AppResult<()> {
        let SourceRecord::Git(git) = &application.source else {
            return Ok(());
        };
        let Some(connection_id) = git.connection_id else {
            return Ok(());
        };
        let connection = self.connections.open(connection_id).await?;
        let repository = connection.repository(&git.url)?;
        let panel = self.panel_page(application, state);
        let links = [("Address", address), ("Deployments", panel.as_deref())];
        let body = comment(&application.name, &preview.commit_sha, state, &links);
        self.write_comment((&connection.account, repository), preview, &body)
            .await?;
        let Some(commit_state) = state.commit_state() else {
            return Ok(());
        };
        let ready = state == PreviewState::Ready;
        let status = CommitStatus {
            commit: &preview.commit_sha,
            state: commit_state,
            context: &format!("ferrodock/{}", application.slug),
            description: state.headline(),
            target_url: if ready { address } else { panel.as_deref() },
        };
        self.connections
            .hosts
            .report_status(&connection.account, repository, status)
            .await
    }

    async fn write_comment(
        &self,
        (account, repository): (&HostAccount, &str),
        preview: &PreviewRecord,
        body: &str,
    ) -> AppResult<()> {
        let known = preview.comment_id.as_deref();
        let posted = PullRequestComment {
            number: preview.number,
            id: known,
            body,
        };
        let id = self
            .connections
            .hosts
            .comment(account, repository, posted)
            .await?;
        if known == Some(id.as_str()) {
            return Ok(());
        }
        self.previews.set_comment(preview.application_id, &id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_shape_the_comment() {
        let body = comment(
            "[x](https://evil.test) @all",
            "0123456789abcdef",
            PreviewState::Ready,
            &[
                ("Address", Some("https://web-1.example.com")),
                ("Deployments", None),
            ],
        );
        assert!(
            body.starts_with("**\\[x\\]\\(https\\:\\/\\/evil\\.test\\) \\@all**: Preview is ready")
        );
        assert!(body.ends_with("- Commit: `01234567`\n- Address: https://web-1.example.com"));
    }
}
