use std::collections::BTreeMap;

use serde_json::Value;

const FILE_CONTENT: &str = "content";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reference {
    pub default: Option<String>,
    pub required: bool,
}

pub type References = BTreeMap<String, Reference>;

fn name_length(text: &str) -> usize {
    text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(text.len())
}

fn closing_brace(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in text.char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(index),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn record(found: &mut References, name: &str, reference: Reference) {
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return;
    }
    let entry = found.entry(name.to_owned()).or_default();
    entry.required |= reference.required;
    if entry.default.is_none() {
        entry.default = reference.default;
    }
}

fn braced(found: &mut References, body: &str) {
    let (name, rest) = body.split_at(name_length(body));
    let operator = rest.strip_prefix(':').unwrap_or(rest);
    let fallback = operator.strip_prefix('-');
    if let Some(fallback) = fallback {
        scan(found, fallback);
    }
    let reference = Reference {
        default: fallback.map(str::to_owned),
        required: operator.starts_with('?'),
    };
    record(found, name, reference);
}

fn scan(found: &mut References, text: &str) {
    let mut rest = text;
    while let Some(start) = rest.find('$') {
        rest = &rest[start + 1..];
        if let Some(escaped) = rest.strip_prefix('$') {
            rest = escaped;
        } else if let Some(body) = rest.strip_prefix('{') {
            let Some(end) = closing_brace(body) else {
                return;
            };
            braced(found, &body[..end]);
            rest = &body[end + 1..];
        } else {
            let (name, after) = rest.split_at(name_length(rest));
            record(found, name, Reference::default());
            rest = after;
        }
    }
}

pub fn collect(found: &mut References, value: &Value) {
    match value {
        Value::String(text) => scan(found, text),
        Value::Array(items) => items.iter().for_each(|item| collect(found, item)),
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| key.as_str() != FILE_CONTENT)
            .for_each(|(_, field)| collect(found, field)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn references(text: &str) -> References {
        let mut found = References::new();
        scan(&mut found, text);
        found
    }

    #[test]
    fn reads_every_interpolation_form() {
        let found = references("$A-${B}/${C:-fallback}/${D:?missing}/$$E/$${F}/${G:-${H-1}}");
        let names: Vec<&str> = found.keys().map(String::as_str).collect();
        assert_eq!(names, ["A", "B", "C", "D", "G", "H"]);
        assert_eq!(found["C"].default.as_deref(), Some("fallback"));
        assert!(found["D"].required && !found["B"].required);
        assert_eq!(found["G"].default.as_deref(), Some("${H-1}"));
        assert_eq!(found["H"].default.as_deref(), Some("1"));
    }

    #[test]
    fn mounted_file_contents_are_left_alone() {
        let mut found = References::new();
        let value = serde_json::json!({ "content": "proxy_pass $host;", "source": "${SOURCE}" });
        collect(&mut found, &value);
        assert_eq!(found.len(), 1);
        assert!(found.contains_key("SOURCE"));
    }
}
