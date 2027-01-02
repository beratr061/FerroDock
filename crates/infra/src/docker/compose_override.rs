use std::collections::BTreeSet;

use bollard::models::HostConfigLogConfig;
use ferrodock_core::{AppError, AppResult, Id};
use serde_json::{Map, Value, json};

use super::MANAGED_LABEL;
use super::images::WORKLOAD_NETWORK;
use super::naming::compose_service_alias;
use super::workloads::APPLICATION_LABEL;

pub const OVERRIDE_FILE: &str = ".ferrodock.override.yml";
const DEFAULT_NETWORK: &str = "default";
const FILES_LABEL: &str = "ferrodock.files";

fn invalid(error: serde_json::Error) -> AppError {
    AppError::validation("COMPOSE_CONFIG_INVALID").with_source(error)
}

#[derive(Debug, Default)]
pub struct Overlay<'a> {
    pub release: &'a str,
    pub refreshed: BTreeSet<String>,
    pub log_limits: Option<HostConfigLogConfig>,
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

fn extended(
    attachment: Attachment<'_>,
    overlay: &Overlay<'_>,
    (name, service): (&String, &Value),
) -> Option<(String, Value)> {
    let mut labels = Map::new();
    let mut additions = Map::new();
    if service.get("network_mode").is_none() {
        let owner = attachment.application_id.to_string();
        labels.insert(MANAGED_LABEL.to_owned(), json!("true"));
        labels.insert(APPLICATION_LABEL.to_owned(), json!(owner));
        let networks = attached_networks(attachment, name, service);
        additions.insert("networks".to_owned(), Value::Object(networks));
    }
    if overlay.refreshed.contains(name) {
        labels.insert(FILES_LABEL.to_owned(), json!(overlay.release));
    }
    if !labels.is_empty() {
        additions.insert("labels".to_owned(), Value::Object(labels));
    }
    if let Some(limits) = &overlay.log_limits
        && service.get("logging").is_none()
    {
        additions.insert("logging".to_owned(), json!({ "options": limits.config }));
    }
    (!additions.is_empty()).then(|| (name.clone(), Value::Object(additions)))
}

pub fn render_override(
    config: &Value,
    attachment: Attachment<'_>,
    overlay: &Overlay<'_>,
) -> AppResult<String> {
    let services = config
        .get("services")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let services: Map<String, Value> = services
        .iter()
        .filter_map(|service| extended(attachment, overlay, service))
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
    use crate::docker::log_limits::log_limits;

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
                "worker": {
                    "image": "busybox",
                    "networks": { "backend": { "aliases": ["jobs"] } },
                    "logging": { "driver": "none" }
                },
                "sidecar": { "image": "busybox", "network_mode": "service:web" }
            }
        });
        let overlay = Overlay {
            release: "r1",
            refreshed: BTreeSet::from(["web".to_owned()]),
            log_limits: Some(log_limits()),
        };
        let output = render_override(&config, attachment(id, isolated_network), &overlay)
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
        let sidecar = &document["services"]["sidecar"];
        assert!(sidecar.get("networks").is_none() && sidecar.get("labels").is_none());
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
    fn limits_logs_and_refreshes_only_where_needed() {
        let services = rendered(Id::new(), None)["services"].clone();
        assert_eq!(services["sidecar"]["logging"]["options"]["max-size"], "10m");
        assert!(services["worker"].get("logging").is_none());
        assert_eq!(services["web"]["labels"][FILES_LABEL], "r1");
        assert!(services["worker"]["labels"].get(FILES_LABEL).is_none());
    }
}
