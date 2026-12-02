use ferrodock_core::{AppError, AppResult, Id};
use serde_json::{Map, Value, json};

use super::MANAGED_LABEL;
use super::images::WORKLOAD_NETWORK;
use super::naming::compose_service_alias;
use super::workloads::APPLICATION_LABEL;

pub const OVERRIDE_FILE: &str = ".ferrodock.override.yml";
const DEFAULT_NETWORK: &str = "default";

fn invalid(error: serde_json::Error) -> AppError {
    AppError::validation("COMPOSE_CONFIG_INVALID").with_source(error)
}

#[derive(Clone, Copy)]
pub struct Attachment<'a> {
    pub application_id: Id,
    pub isolated_network: Option<&'a str>,
}

impl<'a> Attachment<'a> {
    fn key(self) -> &'static str {
        if self.isolated_network.is_some() {
            DEFAULT_NETWORK
        } else {
            WORKLOAD_NETWORK
        }
    }

    fn network(self) -> &'a str {
        self.isolated_network.unwrap_or(WORKLOAD_NETWORK)
    }
}

fn attached_networks(
    attachment: Attachment<'_>,
    name: &str,
    service: &Value,
) -> Map<String, Value> {
    let mut networks: Map<String, Value> = service
        .get("networks")
        .and_then(Value::as_object)
        .map(|existing| {
            existing
                .keys()
                .map(|key| (key.clone(), json!({})))
                .collect()
        })
        .unwrap_or_default();
    if networks.is_empty() {
        networks.insert(DEFAULT_NETWORK.to_owned(), json!({}));
    }
    let alias = compose_service_alias(attachment.application_id, name);
    networks.insert(attachment.key().to_owned(), json!({ "aliases": [alias] }));
    networks
}

fn attached(attachment: Attachment<'_>, name: &str, service: &Value) -> Value {
    json!({
        "labels": {
            MANAGED_LABEL: "true",
            APPLICATION_LABEL: attachment.application_id.to_string(),
        },
        "networks": attached_networks(attachment, name, service),
    })
}

pub fn render_override(rendered_config: &str, attachment: Attachment<'_>) -> AppResult<String> {
    let config: Value = serde_json::from_str(rendered_config).map_err(invalid)?;
    let services = config
        .get("services")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let services: Map<String, Value> = services
        .iter()
        .filter(|(_, service)| service.get("network_mode").is_none())
        .map(|(name, service)| (name.clone(), attached(attachment, name, service)))
        .collect();
    let document = json!({
        "services": services,
        "networks": { attachment.key(): { "external": true, "name": attachment.network() } },
    });
    serde_json::to_string_pretty(&document).map_err(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(application_id: Id, isolated_network: Option<&str>) -> Attachment<'_> {
        Attachment {
            application_id,
            isolated_network,
        }
    }

    fn rendered(id: Id, isolated_network: Option<&str>) -> Value {
        let config = json!({
            "services": {
                "web": { "image": "nginx", "networks": { "default": null } },
                "worker": { "image": "busybox", "networks": { "backend": { "aliases": ["jobs"] } } },
                "sidecar": { "image": "busybox", "network_mode": "service:web" }
            }
        });
        let output = render_override(&config.to_string(), attachment(id, isolated_network))
            .unwrap_or_default();
        serde_json::from_str(&output).unwrap_or_default()
    }

    #[test]
    fn joins_services_to_the_workload_network_with_stable_aliases() {
        let id = Id::new();
        let document = rendered(id, None);
        let web = &document["services"]["web"];
        assert_eq!(web["labels"][APPLICATION_LABEL], id.to_string());
        assert!(web["networks"]["default"].is_object());
        let alias = compose_service_alias(id, "web");
        assert_eq!(web["networks"][WORKLOAD_NETWORK]["aliases"][0], alias);
        let worker = &document["services"]["worker"]["networks"];
        assert!(worker["backend"].is_object());
        assert!(worker.get("default").is_none());
        assert!(document["services"].get("sidecar").is_none());
        assert_eq!(document["networks"][WORKLOAD_NETWORK]["external"], true);
    }

    #[test]
    fn isolated_stacks_never_touch_the_shared_network() {
        let id = Id::new();
        let document = rendered(id, Some("fd-a-isolated"));
        let alias = compose_service_alias(id, "web");
        let web = &document["services"]["web"]["networks"];
        assert_eq!(web["default"]["aliases"][0], alias);
        assert!(document["services"]["worker"]["networks"]["backend"].is_object());
        assert_eq!(document["networks"]["default"]["name"], "fd-a-isolated");
        assert!(!document.to_string().contains(WORKLOAD_NETWORK));
    }

    #[test]
    fn rejects_output_that_is_not_json() {
        assert!(render_override("services: {}", attachment(Id::new(), None)).is_err());
    }
}
