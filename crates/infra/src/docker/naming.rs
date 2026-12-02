use std::path::{Path, PathBuf};

use ferrodock_core::Id;

pub fn short_key(id: Id, length: usize) -> String {
    let simple = id.as_uuid().simple().to_string();
    simple[simple.len().saturating_sub(length)..].to_owned()
}

pub fn application_key(id: Id) -> String {
    short_key(id, 12)
}

pub fn compose_project(application_id: Id) -> String {
    format!("fd-{}", application_key(application_id))
}

pub fn compose_directory(data_dir: &Path, application_id: Id) -> PathBuf {
    data_dir
        .join("apps")
        .join(application_key(application_id))
        .join("compose")
}

pub fn isolated_network(application_id: Id) -> String {
    format!("fd-{}-isolated", application_key(application_id))
}

pub fn compose_service_alias(application_id: Id, service: &str) -> String {
    format!("fd-{}-{service}", application_key(application_id))
}

pub fn application_volume(application_id: Id, name: &str) -> String {
    format!("fd-{}-{name}", application_key(application_id))
}

pub fn network_alias(application_id: Id) -> String {
    format!("fd-{}", application_key(application_id))
}
