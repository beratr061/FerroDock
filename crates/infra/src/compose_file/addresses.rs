use serde_json::Value;

use super::magic::{AddressKey, address_key};
use super::{ComposeFile, environment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub name: String,
    pub service: String,
    pub port: Option<u16>,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedAddress {
    pub service: String,
    pub port: u16,
    pub host: String,
    pub url: String,
}

fn same_name(service: &str, name: &str) -> bool {
    let normalized = service.to_uppercase().replace(['-', '.'], "_");
    normalized == name.to_uppercase().replace('-', "_")
}

fn exposed_port(service: &Value) -> Option<u16> {
    ["expose", "ports"].iter().find_map(|key| {
        let first = service.get(*key)?.as_array()?.first()?;
        let target = first.get("target").unwrap_or(first);
        let text = target
            .as_str()
            .map_or_else(|| target.to_string(), str::to_owned);
        let port = text.split('/').next()?.rsplit(':').next()?;
        port.parse().ok()
    })
}

impl ComposeFile {
    fn declared(&self) -> Vec<Address> {
        self.services()
            .flat_map(|(service, definition)| {
                environment(definition)
                    .into_iter()
                    .filter_map(|(key, value)| {
                        let AddressKey { name, port, .. } = address_key(&key)?;
                        let path = value.unwrap_or_default();
                        (path.is_empty() || path.starts_with('/')).then(|| Address {
                            service: service.clone(),
                            name,
                            port,
                            path,
                        })
                    })
            })
            .collect()
    }

    fn named_after_services(&self, known: &[Address]) -> Vec<Address> {
        let references = self.references();
        references
            .keys()
            .filter_map(|key| address_key(key))
            .filter(|key| known.iter().all(|address| address.name != key.name))
            .filter_map(|key| {
                let (service, _) = self
                    .services()
                    .find(|(service, _)| same_name(service, &key.name))?;
                Some(Address {
                    service: service.clone(),
                    name: key.name,
                    port: key.port,
                    path: String::new(),
                })
            })
            .collect()
    }

    pub fn addresses(&self) -> Vec<Address> {
        let mut found = self.declared();
        found.extend(self.named_after_services(&found));
        found.sort_by_key(|address| {
            let named = same_name(&address.service, &address.name);
            (
                address.name.clone(),
                address.port.is_none(),
                address.port,
                !named,
            )
        });
        found.dedup_by(|next, kept| {
            next.name == kept.name && (next.port.is_none() || next.port == kept.port)
        });
        for address in &mut found {
            let definition = self.services().find(|(name, _)| **name == address.service);
            address.port = address
                .port
                .or_else(|| exposed_port(definition.map(|(_, definition)| definition)?));
        }
        found
    }

    pub fn address_values(&self, published: &[PublishedAddress]) -> Vec<(String, String)> {
        let addresses = self.addresses();
        self.references()
            .into_keys()
            .filter_map(|key| {
                let wanted = address_key(&key)?;
                let address = addresses.iter().find(|address| {
                    address.name == wanted.name
                        && (wanted.port.is_none() || address.port == wanted.port)
                })?;
                let mut offered = published
                    .iter()
                    .filter(|entry| entry.service == address.service);
                let first = offered.clone().next()?;
                let entry = offered
                    .find(|entry| Some(entry.port) == address.port)
                    .unwrap_or(first);
                let value = if wanted.url { &entry.url } else { &entry.host };
                Some((key, value.clone()))
            })
            .collect()
    }
}
