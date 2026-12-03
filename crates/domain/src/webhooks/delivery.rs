use ferrodock_core::crypto::hex;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::Value;
use sha2::Sha256;
use subtle::ConstantTimeEq;

#[derive(Debug, Clone, Copy, Default)]
pub struct Delivery<'a> {
    pub event: Option<&'a str>,
    pub hub_signature: Option<&'a str>,
    pub gitea_signature: Option<&'a str>,
    pub gitlab_token: Option<&'a str>,
    pub body: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Push {
    Branch { name: String, commit: String },
    Tag { name: String, commit: String },
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Push,
    PullRequest,
    Ping,
    Other,
}

fn hmac_hex(secret: &str, body: &[u8]) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        return String::new();
    };
    mac.update(body);
    hex(&mac.finalize().into_bytes())
}

fn same(expected: &str, given: &str) -> bool {
    !expected.is_empty() && bool::from(expected.as_bytes().ct_eq(given.trim().as_bytes()))
}

const GITHUB_COMMIT_LIMIT: usize = 2048;

fn files_of(commit: &Value) -> Option<Vec<String>> {
    let mut files = Vec::new();
    for field in ["added", "modified", "removed"] {
        let paths = commit.get(field)?.as_array()?;
        files.extend(paths.iter().filter_map(Value::as_str).map(str::to_owned));
    }
    Some(files)
}

fn tagged_commit(payload: &Value) -> Option<&str> {
    ["/head_commit/id", "/checkout_sha"]
        .iter()
        .find_map(|pointer| payload.pointer(pointer)?.as_str())
}

fn bitbucket_push(changes: &Value) -> Option<Push> {
    let change = changes.get(0)?;
    let Some(new) = change.get("new").filter(|new| !new.is_null()) else {
        return Some(Push::Deleted);
    };
    let name = new.get("name")?.as_str()?.to_owned();
    let commit = new
        .pointer("/target/hash")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if new.get("type").and_then(Value::as_str) == Some("branch") {
        Some(Push::Branch { name, commit })
    } else {
        Some(Push::Tag { name, commit })
    }
}

impl Delivery<'_> {
    pub fn is_signed_with(&self, secret: &str) -> bool {
        if let Some(header) = self.hub_signature {
            let given = header.trim().strip_prefix("sha256=").unwrap_or_default();
            return same(&hmac_hex(secret, self.body), given);
        }
        if let Some(header) = self.gitea_signature {
            return same(&hmac_hex(secret, self.body), &header.to_ascii_lowercase());
        }
        self.gitlab_token.is_some_and(|token| same(secret, token))
    }

    pub fn event(&self) -> Event {
        match self.event.map(str::trim) {
            Some("push" | "Push Hook" | "Tag Push Hook" | "repo:push") => Event::Push,
            Some(
                "pull_request" | "pull_request_sync" | "pull_request_label" | "Merge Request Hook",
            ) => Event::PullRequest,
            Some("ping") => Event::Ping,
            _ => Event::Other,
        }
    }

    pub fn changed_files(&self) -> Option<Vec<String>> {
        let payload: Value = serde_json::from_slice(self.body).ok()?;
        let first_push = payload
            .get("before")
            .and_then(Value::as_str)
            .is_some_and(|sha| sha.bytes().all(|byte| byte == b'0'));
        let rewritten = first_push || payload.get("forced").and_then(Value::as_bool) == Some(true);
        let commits = payload.get("commits")?.as_array()?;
        let total = ["total_commits_count", "total_commits"]
            .iter()
            .find_map(|field| payload.get(field).and_then(Value::as_u64));
        let listed = u64::try_from(commits.len()).ok()?;
        let complete = !commits.is_empty()
            && commits.len() < GITHUB_COMMIT_LIMIT
            && total.is_none_or(|total| total <= listed);
        if rewritten || !complete {
            return None;
        }
        commits
            .iter()
            .map(files_of)
            .collect::<Option<Vec<_>>>()
            .map(|files| files.concat())
    }

    pub fn push(&self) -> Option<Push> {
        let payload: Value = serde_json::from_slice(self.body).ok()?;
        if let Some(changes) = payload.pointer("/push/changes") {
            return bitbucket_push(changes);
        }
        let reference = payload.get("ref")?.as_str()?;
        let commit = payload
            .get("after")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let deleted = payload.get("deleted").and_then(Value::as_bool) == Some(true)
            || (!commit.is_empty() && commit.bytes().all(|byte| byte == b'0'));
        if deleted {
            return Some(Push::Deleted);
        }
        if let Some(name) = reference.strip_prefix("refs/tags/") {
            return Some(Push::Tag {
                name: name.to_owned(),
                commit: tagged_commit(&payload).unwrap_or(commit).to_owned(),
            });
        }
        Some(Push::Branch {
            name: reference.strip_prefix("refs/heads/")?.to_owned(),
            commit: commit.to_owned(),
        })
    }
}
