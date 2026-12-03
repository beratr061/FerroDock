use std::collections::HashMap;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppResult, Id};
use ferrodock_db::VariableRepo;
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::variables::{SharedOwner, VariableSet};

use super::references::{SharedValues, resolve};
use super::vault::{VariableScope, VariableVault};

type Pairs = Vec<(String, String)>;

#[derive(Default)]
pub struct EffectiveVariables {
    pub all: Pairs,
    pub runtime: Pairs,
    pub build_arguments: Pairs,
    pub build_secrets: Pairs,
}

impl std::fmt::Debug for EffectiveVariables {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EffectiveVariables")
            .field("count", &self.all.len())
            .finish_non_exhaustive()
    }
}

async fn shared_values(
    repo: &dyn VariableRepo,
    vault: &VariableVault,
    organization_id: Id,
    application: &ApplicationRecord,
) -> AppResult<SharedValues> {
    let project = SharedOwner::Project(application.project_id);
    let environment = SharedOwner::Environment(application.environment_id);
    let organization = SharedOwner::Organization(organization_id);
    Ok(SharedValues {
        organization: vault.open_all(&repo.shared(organization).await?)?,
        project: vault.open_all(&repo.shared(project).await?)?,
        environment: vault.open_all(&repo.shared(environment).await?)?,
    })
}

pub async fn effective_variables(
    repo: &dyn VariableRepo,
    secrets: &SecretBox,
    organization_id: Id,
    application: &ApplicationRecord,
) -> AppResult<EffectiveVariables> {
    let vault = VariableVault::new(secrets.clone());
    let records = repo
        .list(VariableSet {
            application_id: application.settings_id(),
            preview: application.preview_of.is_some(),
        })
        .await?;
    let shared = shared_values(repo, &vault, organization_id, application).await?;
    let scopes: HashMap<&str, VariableScope> = records
        .iter()
        .map(|record| (record.key.as_str(), VariableScope::parse(&record.scope)))
        .collect();
    let mut resolved: Vec<_> = resolve(&vault.open_all(&records)?, &shared)?
        .into_iter()
        .collect();
    resolved.sort_by(|left, right| left.0.cmp(&right.0));
    let mut effective = EffectiveVariables::default();
    for (key, plain) in resolved {
        let scope = scopes.get(key.as_str()).copied().unwrap_or_default();
        let pair = (key, plain.value);
        if scope != VariableScope::Build {
            effective.runtime.push(pair.clone());
        }
        if scope != VariableScope::Runtime {
            let build = if plain.secret {
                &mut effective.build_secrets
            } else {
                &mut effective.build_arguments
            };
            build.push(pair.clone());
        }
        effective.all.push(pair);
    }
    Ok(effective)
}
