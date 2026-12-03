use std::path::Path;

use ferrodock_core::crypto::hex;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::applications::GitSourceRecord;
use ferrodock_db::deployments::DeploymentArtifact;
use ferrodock_domain::applications::BuildKind;
use ferrodock_domain::variables::EffectiveVariables;
use ferrodock_infra::builders::{Recipe, Workspace, nixpacks, railpack, static_site};
use ferrodock_infra::docker::{BuildIdentity, BuildOutput, ImageBuild, build_image, label_image};
use ferrodock_infra::git::contained_path;
use sha2::{Digest, Sha256};

use super::artifact::Job;

const BUILDERS_REVISION: &str = "1";

fn fingerprint(git: &GitSourceRecord, variables: &EffectiveVariables) -> String {
    let target = git.options.target.as_deref().unwrap_or_default();
    let flags = format!("{}{}", git.options.submodules, git.options.spa);
    let source = [
        BUILDERS_REVISION,
        &git.url,
        &git.build_kind,
        &git.build_path,
        &git.build_context,
        target,
        &flags,
    ];
    let arguments = variables
        .build_arguments
        .iter()
        .flat_map(|(key, value)| [key.as_str(), value.as_str()]);
    let secret_names = variables.build_secrets.iter().map(|(key, _)| key.as_str());
    let mut digest = Sha256::new();
    for part in source.into_iter().chain(arguments).chain(secret_names) {
        digest.update(part.len().to_be_bytes());
        digest.update(part.as_bytes());
    }
    hex(&digest.finalize())
}

impl Job<'_> {
    pub async fn build(&self, git: &GitSourceRecord) -> AppResult<DeploymentArtifact> {
        let directory = self.ctx.build_dir(self.deployment.id);
        let result = self.build_in(git, &directory).await;
        let _ = tokio::fs::remove_dir_all(&directory).await;
        result
    }

    async fn build_in(
        &self,
        git: &GitSourceRecord,
        directory: &Path,
    ) -> AppResult<DeploymentArtifact> {
        let source = directory.join("source");
        let commit = self.fetch(git, &source).await?;
        let identity = BuildIdentity {
            application_id: &self.application.id.to_string(),
            commit: &commit,
            fingerprint: &fingerprint(git, self.variables),
        };
        let tag = self.names.image_tag();
        if !self.reuse(identity, &tag).await? {
            self.build_source(git, &source, identity, &tag).await?;
        }
        Ok(DeploymentArtifact {
            image_id: self.ctx.docker.image_id(&tag).await?,
            commit_sha: Some(commit),
            image_ref: tag,
        })
    }

    async fn build_source(
        &self,
        git: &GitSourceRecord,
        source: &Path,
        identity: BuildIdentity<'_>,
        tag: &str,
    ) -> AppResult<()> {
        let context = contained_path(source, &git.build_context)?;
        let scratch = source.with_file_name("recipe");
        tokio::fs::create_dir_all(&scratch)
            .await
            .map_err(AppError::internal)?;
        let recipe = self.recipe(git, source, &context, &scratch).await?;
        let labels = identity.labels();
        let build = ImageBuild {
            dockerfile: &recipe.dockerfile,
            context: &context,
            output: BuildOutput::Image {
                tag,
                labels: &labels,
            },
            target: git.options.target.as_deref(),
            arguments: &recipe.arguments,
            secrets: &recipe.secrets,
            fresh: self.rebuild,
        };
        let docker = &self.ctx.docker;
        build_image(docker, build, self.log, self.cancel).await?;
        if recipe.drops_labels {
            label_image(docker, tag, &labels, &scratch).await?;
        }
        Ok(())
    }

    async fn recipe(
        &self,
        git: &GitSourceRecord,
        source: &Path,
        context: &Path,
        scratch: &Path,
    ) -> AppResult<Recipe> {
        let kind = BuildKind::parse(&git.build_kind)?;
        if kind == BuildKind::Dockerfile {
            return Ok(Recipe {
                dockerfile: contained_path(source, &git.build_path)?,
                arguments: self.variables.build_arguments.clone(),
                secrets: self.variables.build_secrets.clone(),
                drops_labels: false,
            });
        }
        tokio::fs::remove_dir_all(source.join(".git"))
            .await
            .map_err(AppError::internal)?;
        let workspace = Workspace {
            docker: &self.ctx.docker,
            context,
            scratch,
            cache_key: &self.names.application_key,
            arguments: &self.variables.build_arguments,
            secrets: &self.variables.build_secrets,
            fresh: self.rebuild,
        };
        match kind {
            BuildKind::Railpack => railpack(workspace, self.log, self.cancel).await,
            BuildKind::Nixpacks => nixpacks(workspace, self.log, self.cancel).await,
            BuildKind::Static => {
                contained_path(context, &git.build_path)?;
                static_site(workspace, &git.build_path, git.options.spa).await
            }
            BuildKind::Dockerfile | BuildKind::Compose => {
                Err(AppError::validation("BUILD_KIND_INVALID"))
            }
        }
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
    use ferrodock_db::applications::BuildOptions;

    use super::*;

    fn source(path: &str) -> GitSourceRecord {
        GitSourceRecord {
            url: "https://example.com/a".to_owned(),
            branch: "main".to_owned(),
            connection_id: None,
            build_kind: "dockerfile".to_owned(),
            build_path: path.to_owned(),
            build_context: ".".to_owned(),
            options: BuildOptions::default(),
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
