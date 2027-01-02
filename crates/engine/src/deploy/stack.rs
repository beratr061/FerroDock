use std::collections::BTreeMap;
use std::path::Path;

use ferrodock_core::{AppError, AppResult};
use ferrodock_db::applications::ComposeSource;
use ferrodock_db::deployments::DeploymentArtifact;
use ferrodock_domain::variables::keep_generated;
use ferrodock_infra::compose_file::{ComposeFile, PublishedAddress, StackFile};
use ferrodock_infra::docker::{
    ComposeTarget, ComposeUp, STACK_FILE, StackContents, compose_directory, compose_up,
    staging_directory,
};
use ferrodock_infra::git::remove_checkout;

use super::artifact::Job;
use super::environment::public_url;

pub struct Stack<'a> {
    pub file: &'a str,
    pub directory: &'a Path,
    pub variables: &'a [(String, String)],
    pub isolated: bool,
    pub one_shot: &'a [String],
    pub contents: StackContents<'a>,
}

async fn write_file(directory: &Path, path: &str, content: &str) -> AppResult<()> {
    let target = directory.join(path);
    let parent = target.parent().unwrap_or(directory);
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(AppError::internal)?;
    tokio::fs::write(&target, content)
        .await
        .map_err(AppError::internal)
}

impl Job<'_> {
    pub async fn start_stack(&self, stack: Stack<'_>) -> AppResult<String> {
        let project = self.names.compose_project();
        let compose = ComposeUp {
            project: &project,
            variables: stack.variables,
            file: stack.file,
            directory: stack.directory,
            application_id: self.application.id,
            trusted: self.application.compose_trusted,
            isolated: stack.isolated,
            one_shot: stack.one_shot,
            contents: stack.contents,
        };
        let target = ComposeTarget {
            panel: &self.ctx.fleet.panel().docker,
            docker: &self.ctx.docker,
            ssh: self.ctx.ssh.as_ref(),
        };
        compose_up(target, compose, self.log, self.cancel).await?;
        Ok(format!("compose:{project}"))
    }

    pub async fn stored_stack(&self, source: &ComposeSource) -> AppResult<DeploymentArtifact> {
        let compose = ComposeFile::parse(&source.content)?;
        let layout = compose.layout()?;
        let variables = self.stack_variables(&compose).await?;
        let directory = compose_directory(&self.ctx.data_dir, self.application.id);
        let staged = staging_directory(&directory);
        remove_checkout(&staged).await?;
        write_file(&staged, STACK_FILE, &layout.document).await?;
        for StackFile { path, content } in &layout.files {
            write_file(&staged, path, content).await?;
        }
        let unchanged_root = layout
            .files
            .first()
            .and_then(|file| file.path.split('/').next());
        let stack = Stack {
            file: STACK_FILE,
            directory: &directory,
            variables: &variables,
            isolated: source.isolated,
            one_shot: &layout.one_shot,
            contents: StackContents::Generated { unchanged_root },
        };
        let image_ref = self.start_stack(stack).await?;
        Ok(DeploymentArtifact {
            image_id: image_ref.clone(),
            image_ref,
            commit_sha: None,
        })
    }

    async fn stack_variables(&self, compose: &ComposeFile) -> AppResult<Vec<(String, String)>> {
        let mut variables: BTreeMap<String, String> = self.variables.all.iter().cloned().collect();
        let created = compose.missing_secrets(&variables);
        if !created.is_empty() {
            self.log
                .step(&format!("Generating {} secrets", created.len()))
                .await;
            let vault = (self.ctx.variables.as_ref(), &self.ctx.secrets);
            keep_generated(vault, self.application, &created).await?;
            variables.extend(created);
        }
        let domains = self.ctx.domains.list(self.application.id).await?;
        let published: Vec<PublishedAddress> = domains
            .iter()
            .filter(|domain| domain.options.enabled)
            .filter_map(|domain| {
                Some(PublishedAddress {
                    service: domain.service.clone()?,
                    port: domain.container_port,
                    host: domain.host.clone(),
                    url: public_url(domain),
                })
            })
            .collect();
        for (key, value) in compose.address_values(&published) {
            variables.entry(key).or_insert(value);
        }
        Ok(variables.into_iter().collect())
    }
}
