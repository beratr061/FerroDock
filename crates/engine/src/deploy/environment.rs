use ferrodock_core::AppResult;
use ferrodock_db::applications::SourceRecord;
use ferrodock_db::deployments::DeploymentArtifact;
use ferrodock_db::domains::DomainRecord;

use super::artifact::Job;

const DEFAULT_PORT: u16 = 3000;
const PORT_AWARE_BUILDERS: [&str; 2] = ["railpack", "nixpacks"];

type Pairs = Vec<(String, String)>;

pub(super) fn public_url(domain: &DomainRecord) -> String {
    let scheme = if domain.https { "https" } else { "http" };
    let path = domain.path_prefix.trim_end_matches('/');
    format!("{scheme}://{}{path}", domain.host)
}

fn panel_values(
    (branch, tag): (Option<&str>, Option<&str>),
    commit: Option<&str>,
    domain: Option<&DomainRecord>,
) -> Pairs {
    let values = [
        ("FERRODOCK_FQDN", domain.map(|domain| domain.host.clone())),
        ("FERRODOCK_URL", domain.map(public_url)),
        ("FERRODOCK_BRANCH", branch.map(str::to_owned)),
        ("FERRODOCK_TAG", tag.map(str::to_owned)),
        ("SOURCE_COMMIT", commit.map(str::to_owned)),
    ];
    values
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key.to_owned(), value)))
        .collect()
}

fn assigned_port(source: &SourceRecord, domain: Option<&DomainRecord>) -> Option<(String, String)> {
    let SourceRecord::Git(git) = source else {
        return None;
    };
    PORT_AWARE_BUILDERS
        .contains(&git.build_kind.as_str())
        .then(|| {
            let port = domain.map_or(DEFAULT_PORT, |domain| domain.container_port);
            ("PORT".to_owned(), port.to_string())
        })
}

fn merged(own: &Pairs, provided: &Pairs) -> Vec<String> {
    let extra = provided
        .iter()
        .filter(|(key, _)| own.iter().all(|(name, _)| name != key));
    own.iter()
        .chain(extra)
        .map(|(key, value)| format!("{key}={value}"))
        .collect()
}

impl Job<'_> {
    pub async fn runtime_environment(
        &self,
        artifact: &DeploymentArtifact,
    ) -> AppResult<Vec<String>> {
        let domains = self.ctx.domains.list(self.application.id).await?;
        let domain = domains.iter().find(|domain| domain.options.enabled);
        let branch = match &self.application.source {
            SourceRecord::Git(git) => Some(git.branch.as_str()),
            SourceRecord::Image(_) | SourceRecord::Compose(_) => None,
        };
        let revision = (branch, self.deployment.git_tag.as_deref());
        let mut provided = panel_values(revision, artifact.commit_sha.as_deref(), domain);
        provided.extend(assigned_port(&self.application.source, domain));
        Ok(merged(&self.variables.runtime, &provided))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_variables_win_over_provided_ones() {
        let own = vec![("SOURCE_COMMIT".to_owned(), "mine".to_owned())];
        let provided = panel_values((Some("main"), None), Some("abc"), None);
        assert_eq!(
            merged(&own, &provided),
            ["SOURCE_COMMIT=mine", "FERRODOCK_BRANCH=main"]
        );
    }
}
