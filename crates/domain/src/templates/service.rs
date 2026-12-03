use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::variables::VariableSet;
use ferrodock_infra::compose_file::Setting;
use ferrodock_infra::template_catalog::TemplateCatalog;

use super::model::{AddressChoice, InstallInput, TemplateDetail, TemplateSummary};
use crate::applications::{
    Application, ApplicationService, ComposeSource, NewApplicationInput, SourceInput,
};
use crate::audit::Actor;
use crate::deployments::DeploymentService;
use crate::domains::{DomainOptionsInput, DomainService, NewDomainInput};
use crate::variables::{VariableInput, VariableScope, VariableService};

const SECRET_HINTS: [&str; 5] = ["PASS", "SECRET", "TOKEN", "_KEY", "DSN"];

pub struct TemplateParts {
    pub catalog: TemplateCatalog,
    pub applications: ApplicationService,
    pub variables: VariableService,
    pub domains: DomainService,
    pub deployments: DeploymentService,
}

impl std::fmt::Debug for TemplateParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TemplateParts")
    }
}

#[derive(Clone)]
pub struct TemplateService {
    parts: Arc<TemplateParts>,
}

impl std::fmt::Debug for TemplateService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TemplateService")
    }
}

fn chosen_settings(
    settings: &[Setting],
    given: &[(String, String)],
) -> AppResult<Vec<VariableInput>> {
    let mut chosen = Vec::new();
    for Setting {
        key,
        default,
        required,
    } in settings
    {
        let value = given
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.clone())
            .or_else(|| default.clone().filter(|value| !value.contains('$')))
            .filter(|value| !value.is_empty());
        match value {
            Some(value) => chosen.push(VariableInput {
                key: key.clone(),
                value: Some(value),
                secret: SECRET_HINTS
                    .iter()
                    .any(|hint| key.to_uppercase().contains(hint)),
                scope: VariableScope::Runtime,
            }),
            None if *required => {
                return Err(AppError::validation("TEMPLATE_SETTING_REQUIRED")
                    .with_param("key", key.as_str()));
            }
            None => {}
        }
    }
    Ok(chosen)
}

impl TemplateService {
    pub fn new(parts: TemplateParts) -> Self {
        Self {
            parts: Arc::new(parts),
        }
    }

    pub async fn list(&self) -> AppResult<Vec<TemplateSummary>> {
        let templates = self.parts.catalog.templates().await?;
        Ok(templates
            .iter()
            .map(|(id, template)| TemplateSummary::describe(id, template))
            .collect())
    }

    pub async fn get(&self, id: &str) -> AppResult<TemplateDetail> {
        let templates = self.parts.catalog.templates().await?;
        let template = templates
            .get(id)
            .ok_or_else(|| AppError::not_found("TEMPLATE_NOT_FOUND"))?;
        TemplateDetail::describe(id, template)
    }

    pub async fn install(
        &self,
        actor: Actor<'_>,
        environment_id: Id,
        input: InstallInput,
    ) -> AppResult<Application> {
        let template = self.get(&input.template_id).await?;
        let settings = chosen_settings(&template.settings, &input.settings)?;
        let description: String = template.summary.slogan.chars().take(300).collect();
        let application = NewApplicationInput {
            name: input.name,
            server_id: input.server_id,
            description: Some(description),
            source: SourceInput::Compose(ComposeSource {
                content: template.compose,
                isolated: true,
            }),
            strategy: None,
        };
        let application = self
            .parts
            .applications
            .create(actor, environment_id, application)
            .await?;
        let prepared = self
            .prepare(actor, application.id, settings, input.addresses)
            .await;
        if let Err(error) = prepared {
            self.parts
                .applications
                .discard(actor.principal, application.id)
                .await?;
            return Err(error);
        }
        self.parts
            .deployments
            .deploy(actor, application.id, false)
            .await?;
        Ok(application)
    }

    async fn prepare(
        &self,
        actor: Actor<'_>,
        id: Id,
        settings: Vec<VariableInput>,
        addresses: Vec<AddressChoice>,
    ) -> AppResult<()> {
        let set = VariableSet {
            application_id: id,
            preview: false,
        };
        self.parts.variables.replace(actor, set, settings).await?;
        let several = addresses.len() > 1;
        for address in addresses {
            self.add_address(actor, id, address, several).await?;
        }
        Ok(())
    }

    async fn add_address(
        &self,
        actor: Actor<'_>,
        id: Id,
        address: AddressChoice,
        several: bool,
    ) -> AppResult<()> {
        let chosen = address.host.filter(|host| !host.trim().is_empty());
        let automatic = chosen.is_none();
        let host = if let Some(host) = chosen {
            host
        } else {
            let routing = self.parts.domains.routing(actor.principal, id).await?;
            let Some(suggested) = routing.suggested_host else {
                return Ok(());
            };
            if several {
                let service = address.service.replace(['_', '.'], "-");
                format!("{service}-{}-{suggested}", address.port)
            } else {
                suggested
            }
        };
        let domain = NewDomainInput {
            host,
            path_prefix: address.path,
            container_port: address.port,
            https: address.https && !automatic,
            service: Some(address.service),
            basic_auth: None,
            options: DomainOptionsInput::default(),
        };
        self.parts.domains.add(actor, id, domain).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(key: &str, default: Option<&str>, required: bool) -> Setting {
        Setting {
            key: key.to_owned(),
            default: default.map(str::to_owned),
            required,
        }
    }

    #[test]
    fn defaults_are_kept_and_required_settings_enforced() {
        let settings = [
            setting("LOG_LEVEL", Some("info"), false),
            setting("SMTP_PASSWORD", None, false),
            setting("URL", Some("${OTHER}"), false),
            setting("LICENSE", None, true),
        ];
        assert!(chosen_settings(&settings, &[]).is_err());
        let given = [
            ("LICENSE".to_owned(), "abc".to_owned()),
            ("SMTP_PASSWORD".to_owned(), "x".to_owned()),
            ("UNKNOWN".to_owned(), "y".to_owned()),
        ];
        let chosen = chosen_settings(&settings, &given).unwrap_or_default();
        let keys: Vec<(&str, bool)> = chosen
            .iter()
            .map(|variable| (variable.key.as_str(), variable.secret))
            .collect();
        assert_eq!(
            keys,
            [
                ("LOG_LEVEL", false),
                ("SMTP_PASSWORD", true),
                ("LICENSE", false)
            ]
        );
    }
}
