mod model;
mod service;

pub use ferrodock_infra::template_catalog::TemplateCatalog;
pub use model::{AddressChoice, InstallInput, TemplateAddress, TemplateDetail, TemplateSummary};
pub use service::{TemplateParts, TemplateService};
