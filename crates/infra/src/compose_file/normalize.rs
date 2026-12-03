use ferrodock_core::AppResult;
use ferrodock_core::crypto::hex;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::{ComposeFile, invalid};
use crate::git::validate_relative_path;

const CONTENT_ROOT: &str = "content-";
const ONE_SHOT: &str = "exclude_from_hc";
const VOLUME_HINTS: [&str; 3] = ["content", "is_directory", "isDirectory"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct StackLayout {
    pub document: String,
    pub files: Vec<StackFile>,
    pub one_shot: Vec<String>,
}

fn relative_path(source: &str) -> Option<String> {
    let path = source.strip_prefix("./").unwrap_or(source);
    let relative = source == "." || source.starts_with("./") || source.starts_with("../");
    relative.then(|| path.trim_end_matches('/').to_owned())
}

fn volume_name(path: &str) -> String {
    let name: String = path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("files-{}", name.trim_matches('-')).to_lowercase()
}

fn mounts(service: &mut Value) -> impl Iterator<Item = &mut Value> {
    service
        .get_mut("volumes")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
}

fn take_file(mount: &mut Value) -> AppResult<Option<StackFile>> {
    let Some(fields) = mount.as_object_mut() else {
        return Ok(None);
    };
    let content = fields.get("content").and_then(Value::as_str);
    let source = fields.get("source").and_then(Value::as_str);
    let file = match (content, source) {
        (Some(content), Some(source)) => {
            let path = source.strip_prefix("./").unwrap_or(source);
            validate_relative_path(path)?;
            Some(StackFile {
                path: path.to_owned(),
                content: content.to_owned(),
            })
        }
        _ => None,
    };
    for hint in VOLUME_HINTS {
        fields.remove(hint);
    }
    Ok(file)
}

fn holds_files(path: &str, files: &[StackFile]) -> bool {
    files
        .iter()
        .any(|file| file.path == path || file.path.starts_with(&format!("{path}/")))
}

fn is_volume_name(source: &str) -> bool {
    source.starts_with(|c: char| c.is_ascii_alphanumeric())
        && source
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn mount_source(mount: &Value) -> Option<(&str, bool)> {
    match mount {
        Value::String(text) => text.split_once(':').map(|(source, _)| (source, true)),
        other => {
            let source = other.get("source")?.as_str()?;
            Some((source, other.get("type")?.as_str()? == "volume"))
        }
    }
}

fn set_source(mount: &mut Value, previous: &str, source: &str) {
    match mount {
        Value::String(text) => *text = format!("{source}{}", &text[previous.len()..]),
        other => other["source"] = json!(source),
    }
}

fn digest(files: &[StackFile]) -> String {
    let mut hasher = Sha256::new();
    for file in files {
        hasher.update(format!("{}\0{}\0", file.path, file.content));
    }
    hex(&hasher.finalize()[..6])
}

fn follow_content(mount: &mut Value, files: &[StackFile], root: &str) {
    let Some((source, _)) = mount_source(mount) else {
        return;
    };
    let source = source.to_owned();
    let path = source.strip_prefix("./").unwrap_or(&source);
    let path = path.trim_end_matches('/');
    if holds_files(path, files) {
        set_source(mount, &source, &format!("./{root}/{path}"));
    }
}

fn volume_behind(mount: &mut Value) -> Option<String> {
    let (source, may_be_named) = mount_source(mount)?;
    let source = source.to_owned();
    if may_be_named && is_volume_name(&source) {
        return Some(source);
    }
    let path = relative_path(&source).filter(|path| !path.starts_with(CONTENT_ROOT))?;
    validate_relative_path(&path).ok()?;
    let name = volume_name(&path);
    set_source(mount, &source, &name);
    if let Some(fields) = mount.as_object_mut() {
        fields.insert("type".to_owned(), json!("volume"));
        fields.remove("bind");
    }
    Some(name)
}

fn release_name(service: &mut Map<String, Value>) {
    let Some(Value::String(name)) = service.remove("container_name") else {
        return;
    };
    if !service.contains_key("networks") && !service.contains_key("network_mode") {
        service.insert(
            "networks".to_owned(),
            json!({ "default": { "aliases": [name] } }),
        );
    }
}

fn settle(service: &mut Map<String, Value>) -> bool {
    release_name(service);
    let one_shot = service.remove(ONE_SHOT).is_some();
    if !one_shot && !service.contains_key("restart") {
        service.insert("restart".to_owned(), json!("unless-stopped"));
    }
    one_shot
}

fn section<'a>(
    document: &'a mut Map<String, Value>,
    key: &str,
) -> AppResult<&'a mut Map<String, Value>> {
    let entry = document.entry(key).or_insert_with(|| json!({}));
    if entry.is_null() {
        *entry = json!({});
    }
    entry.as_object_mut().ok_or_else(|| invalid(&key))
}

impl ComposeFile {
    pub fn layout(&self) -> AppResult<StackLayout> {
        let mut document = self.document.clone();
        let services = section(&mut document, "services")?;
        let mut files = Vec::new();
        for mount in services.values_mut().flat_map(mounts) {
            files.extend(take_file(mount)?);
        }
        let root = format!("{CONTENT_ROOT}{}", digest(&files));
        for mount in services.values_mut().flat_map(mounts) {
            follow_content(mount, &files, &root);
        }
        let volumes: Vec<String> = services
            .values_mut()
            .flat_map(mounts)
            .filter_map(volume_behind)
            .collect();
        for file in &mut files {
            file.path = format!("{root}/{}", file.path);
        }
        let one_shot = services
            .iter_mut()
            .filter_map(|(name, service)| settle(service.as_object_mut()?).then(|| name.clone()))
            .collect();
        for name in volumes {
            section(&mut document, "volumes")?
                .entry(name)
                .or_insert(Value::Null);
        }
        Ok(StackLayout {
            document: serde_json::to_string_pretty(&document).map_err(|error| invalid(&error))?,
            files,
            one_shot,
        })
    }
}
