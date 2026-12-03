mod effective;
mod references;
mod service;
mod shared;
mod validate;
mod vault;

pub use effective::{EffectiveVariables, effective_variables, keep_generated};
pub use ferrodock_db::variables::VariableSet;
pub use service::VariableService;
pub use shared::{SharedRepos, SharedScope, SharedVariableService};
pub use validate::MAX_VARIABLES;
pub use vault::{Variable, VariableInput, VariableScope};
