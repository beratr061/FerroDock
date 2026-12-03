use serde_json::Value;

use super::ComposeFile;

const HOST_OPTIONS: [&str; 9] = [
    "privileged",
    "cap_add",
    "devices",
    "pid",
    "ipc",
    "userns_mode",
    "volumes_from",
    "sysctls",
    "cgroup_parent",
];

fn mounts_host_path(service: &Value) -> bool {
    let sources = service.get("volumes").and_then(Value::as_array);
    sources.into_iter().flatten().any(|mount| {
        let source = mount
            .as_str()
            .or_else(|| mount.get("source").and_then(Value::as_str));
        source.is_some_and(|source| source.starts_with(['/', '~']))
    })
}

fn uses_host_network(service: &Value) -> bool {
    let mode = service.get("network_mode").and_then(Value::as_str);
    mode.is_some_and(|mode| mode == "host" || mode.starts_with("container:"))
}

impl ComposeFile {
    pub fn wants_host_access(&self) -> bool {
        self.services().any(|(_, service)| {
            HOST_OPTIONS
                .iter()
                .any(|option| service.get(*option).is_some())
                || mounts_host_path(service)
                || uses_host_network(service)
        })
    }
}
