use ferrodock_core::{AppResult, Id};
use ferrodock_infra::compose_file::{ComposeFile, Setting};
use ferrodock_infra::template_catalog::Template;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSummary {
    pub id: String,
    pub name: String,
    pub slogan: String,
    pub category: String,
    pub tags: Vec<String>,
    pub documentation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateAddress {
    pub service: String,
    pub port: Option<u16>,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct TemplateDetail {
    pub summary: TemplateSummary,
    pub compose: String,
    pub addresses: Vec<TemplateAddress>,
    pub settings: Vec<Setting>,
    pub wants_host_access: bool,
}

#[derive(Debug, Clone)]
pub struct AddressChoice {
    pub service: String,
    pub port: u16,
    pub path: Option<String>,
    pub host: Option<String>,
    pub https: bool,
}

#[derive(Debug)]
pub struct InstallInput {
    pub template_id: String,
    pub name: String,
    pub server_id: Option<Id>,
    pub addresses: Vec<AddressChoice>,
    pub settings: Vec<(String, String)>,
}

fn display_name(id: &str) -> String {
    let words = id.split(['-', '_']).map(|word| {
        let mut letters = word.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    });
    words.collect::<Vec<String>>().join(" ")
}

impl TemplateSummary {
    pub fn describe(id: &str, template: &Template) -> Self {
        let documentation = template.documentation.as_deref();
        Self {
            name: display_name(id),
            id: id.to_owned(),
            slogan: template.slogan.clone().unwrap_or_default(),
            category: template.category.clone().unwrap_or_default(),
            tags: template.tags.clone().unwrap_or_default(),
            documentation: documentation
                .filter(|url| url.starts_with("https://"))
                .map(str::to_owned),
        }
    }
}

impl TemplateDetail {
    pub fn describe(id: &str, template: &Template) -> AppResult<Self> {
        let compose = template.compose()?;
        let file = ComposeFile::parse(&compose)?;
        let addresses = file
            .addresses()
            .into_iter()
            .map(|address| TemplateAddress {
                service: address.service,
                port: address.port.or_else(|| template.main_port()),
                path: address.path,
            })
            .collect();
        Ok(Self {
            summary: TemplateSummary::describe(id, template),
            addresses,
            settings: file.settings(),
            wants_host_access: file.wants_host_access(),
            compose,
        })
    }
}
