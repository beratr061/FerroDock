use std::path::Path;

use ferrodock_core::AppResult;
use ferrodock_core::crypto::hex;
use ferrodock_db::applications::GitSourceRecord;
use ferrodock_db::deployments::DeploymentArtifact;
use ferrodock_domain::variables::EffectiveVariables;
use ferrodock_infra::docker::{BuildIdentity, ImageBuild, build_image};
use ferrodock_infra::git::contained_path;
use sha2::{Digest, Sha256};

use super::artifact::Job;

fn fingerprint(git: &GitSourceRecord, variables: &EffectiveVariables) -> String {
    let source = [&git.url, &git.build_path, &git.build_context];
    let arguments = variables
        .build_arguments
        .iter()
        .flat_map(|(key, value)| [key, value]);
    let secret_names = variables.build_secrets.iter().map(|(key, _)| key);
    let mut digest = Sha256::new();
    for part in source.into_iter().chain(arguments).chain(secret_names) {
        digest.update(part.len().to_be_bytes());
        digest.update(part.as_bytes());
    }
    hex(&digest.finalize())
}

impl Job<'_> {
    pub async fn build(&self, git: &GitSourceRecord) -> AppResult<DeploymentArtifact> {
        let workspace = self.ctx.build_dir(self.deployment.id);
        let result = self.build_in(git, &workspace).await;
        let _ = tokio::fs::remove_dir_all(&workspace).await;
        result
    }

    async fn build_in(
        &self,
        git: &GitSourceRecord,
        workspace: &Path,
    ) -> AppResult<DeploymentArtifact> {
        let commit = self.fetch(git, workspace).await?;
        let identity = BuildIdentity {
            application_id: &self.application.id.to_string(),
            commit: &commit,
            fingerprint: &fingerprint(git, self.variables),
        };
        let tag = self.names.image_tag();
        if !self.reuse(identity, &tag).await? {
            let build = ImageBuild {
                dockerfile: &contained_path(workspace, &git.build_path)?,
                context: &contained_path(workspace, &git.build_context)?,
                tag: &tag,
                labels: &identity.labels(),
                arguments: &self.variables.build_arguments,
                secrets: &self.variables.build_secrets,
                fresh: self.rebuild,
            };
            build_image(build, self.log, self.cancel).await?;
        }
        Ok(DeploymentArtifact {
            image_id: self.ctx.docker.image_id(&tag).await?,
            commit_sha: Some(commit),
            image_ref: tag,
        })
    }

    async fn reuse(&self, identity: BuildIdentity<'_>, tag: &str) -> AppResult<bool> {
        if self.rebuild {
            return Ok(false);
        }
        let Some(image) = self.ctx.docker.find_build(identity).await? else {
            return Ok(false);
        };
        self.ctx.docker.tag_image(&image, tag).await?;
        self.log
            .step("This commit is already built with the same settings; reusing its image")
            .await;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str) -> GitSourceRecord {
        GitSourceRecord {
            url: "https://example.com/a".to_owned(),
            branch: "main".to_owned(),
            build_kind: "dockerfile".to_owned(),
            build_path: path.to_owned(),
            build_context: ".".to_owned(),
        }
    }

    fn pair(key: &str, value: &str) -> (String, String) {
        (key.to_owned(), value.to_owned())
    }

    #[test]
    fn fingerprint_follows_build_inputs_but_not_secret_values() {
        let plain = EffectiveVariables::default();
        let base = fingerprint(&source("Dockerfile"), &plain);
        assert_eq!(base, fingerprint(&source("Dockerfile"), &plain));
        assert_ne!(base, fingerprint(&source("Dockerfile.prod"), &plain));
        let with = |arguments, secrets| EffectiveVariables {
            build_arguments: arguments,
            build_secrets: secrets,
            ..EffectiveVariables::default()
        };
        let first = with(vec![pair("A", "BC")], vec![pair("T", "1")]);
        let shifted = with(vec![pair("AB", "C")], vec![pair("T", "1")]);
        let rotated = with(vec![pair("A", "BC")], vec![pair("T", "2")]);
        let of = |variables| fingerprint(&source("Dockerfile"), variables);
        assert_ne!(of(&first), of(&shifted));
        assert_eq!(of(&first), of(&rotated));
    }
}
