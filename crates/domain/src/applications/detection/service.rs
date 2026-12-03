use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_infra::git::{survey_repository, validate_relative_path};

use super::BuildSuggestion;
use super::rules::{suggest, wanted_files};
use crate::applications::git_access::GitSecrets;
use crate::applications::service::ApplicationService;
use crate::auth::{Principal, Role};

#[derive(Debug)]
pub struct DetectionInput {
    pub url: String,
    pub branch: String,
    pub directory: String,
    pub application_id: Option<Id>,
    pub connection_id: Option<Id>,
}

fn clones_from(record: &ApplicationRecord, url: &str) -> bool {
    matches!(&record.source, SourceRecord::Git(git) if git.url == url)
}

impl ApplicationService {
    pub async fn detect_build(
        &self,
        principal: &Principal,
        input: DetectionInput,
    ) -> AppResult<Vec<BuildSuggestion>> {
        principal.require(Role::Developer)?;
        validate_relative_path(&input.directory)?;
        let secrets = self.detection_secrets(principal, &input).await?;
        let runtime = &self.runtime;
        let _permit = runtime
            .surveys
            .acquire()
            .await
            .map_err(AppError::internal)?;
        let known_hosts = runtime.data_dir.join("ssh").join("known_hosts");
        let scratch = runtime
            .data_dir
            .join("builds")
            .join(format!("survey-{}", Id::new()));
        let survey = survey_repository(
            secrets.access(&input.url, &known_hosts),
            &input.branch,
            &scratch,
            |files| wanted_files(files, &input.directory),
        )
        .await?;
        Ok(suggest(&survey, &input.directory))
    }

    async fn detection_secrets(
        &self,
        principal: &Principal,
        input: &DetectionInput,
    ) -> AppResult<GitSecrets> {
        if let Some(id) = input.connection_id {
            let organization_id = principal.organization_id;
            self.connections
                .check_source(organization_id, id, &input.url)
                .await?;
            return GitSecrets::connected(&self.connections, id, &input.url).await;
        }
        let Some(id) = input.application_id else {
            return Ok(GitSecrets::default());
        };
        let record = self.owned(principal, id).await?;
        if clones_from(&record, &input.url) {
            GitSecrets::open(
                (self.repo.as_ref(), &self.secrets),
                &self.connections,
                &record,
            )
            .await
        } else {
            Ok(GitSecrets::default())
        }
    }
}
