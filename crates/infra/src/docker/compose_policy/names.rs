use ferrodock_core::{AppError, AppResult};
use serde_json::{Map, Value};

const PANEL_PREFIXES: [&str; 2] = ["ferrodock", "fd-"];

fn belongs_to_panel(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    PANEL_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
}

fn aliases(service: &Map<String, Value>) -> impl Iterator<Item = &str> {
    service
        .get("networks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::values)
        .filter_map(|network| network.get("aliases")?.as_array())
        .flatten()
        .filter_map(Value::as_str)
}

pub(super) fn check_network_names(scope: &str, service: &Map<String, Value>) -> AppResult<()> {
    let hostname = service.get("hostname").and_then(Value::as_str);
    let mut names = [scope].into_iter().chain(hostname).chain(aliases(service));
    match names.find(|name| belongs_to_panel(name)) {
        Some(name) => Err(AppError::validation("COMPOSE_NAME_RESERVED")
            .with_param("service", scope)
            .with_param("name", name)),
        None => Ok(()),
    }
}
