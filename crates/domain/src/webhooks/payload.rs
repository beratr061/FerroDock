use serde_json::Value;

use super::delivery::Delivery;

const SKIP_MARKERS: [&str; 3] = ["[skip ci]", "[ci skip]", "[no ci]"];
const PREVIEW_ACTIONS: [&str; 10] = [
    "opened",
    "reopened",
    "synchronize",
    "synchronized",
    "labeled",
    "label_updated",
    "ready_for_review",
    "open",
    "reopen",
    "update",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequest {
    pub number: i64,
    pub title: String,
    pub web_url: String,
    pub branch: String,
    pub commit: String,
    pub target_branch: String,
    pub labels: Vec<String>,
    pub open: bool,
    pub from_fork: bool,
    pub may_start: bool,
}

fn text(value: &Value, pointer: &str) -> Option<String> {
    value.pointer(pointer)?.as_str().map(str::to_owned)
}

fn labels(value: Option<&Value>, key: &str) -> Vec<String> {
    let listed = value.and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .filter_map(|label| label.get(key)?.as_str())
        .map(str::to_owned)
        .collect()
}

fn may_start(action: Option<&Value>) -> bool {
    action
        .and_then(Value::as_str)
        .is_some_and(|action| PREVIEW_ACTIONS.contains(&action))
}

fn gitlab(payload: &Value) -> Option<PullRequest> {
    let request = payload.get("object_attributes")?;
    let source_project = request.get("source_project_id")?.as_i64()?;
    Some(PullRequest {
        number: request.get("iid")?.as_i64()?,
        title: text(request, "/title")?,
        web_url: text(request, "/url")?,
        branch: text(request, "/source_branch")?,
        commit: text(request, "/last_commit/id")?,
        target_branch: text(request, "/target_branch")?,
        labels: labels(payload.get("labels"), "title"),
        open: text(request, "/state")? == "opened",
        from_fork: source_project != request.get("target_project_id")?.as_i64()?,
        may_start: may_start(request.get("action")),
    })
}

fn github(payload: &Value) -> Option<PullRequest> {
    let request = payload.get("pull_request")?;
    let source = text(request, "/head/repo/full_name");
    Some(PullRequest {
        number: request.get("number")?.as_i64()?,
        title: text(request, "/title")?,
        web_url: text(request, "/html_url")?,
        branch: text(request, "/head/ref")?,
        commit: text(request, "/head/sha")?,
        target_branch: text(request, "/base/ref")?,
        labels: labels(request.get("labels"), "name"),
        open: text(request, "/state")? == "open",
        from_fork: source.is_none() || source != text(request, "/base/repo/full_name"),
        may_start: may_start(payload.get("action")),
    })
}

pub(crate) fn asks_to_skip(message: &str) -> bool {
    let message = message.to_lowercase();
    SKIP_MARKERS.iter().any(|marker| message.contains(marker))
}

impl Delivery<'_> {
    fn payload(&self) -> Option<Value> {
        serde_json::from_slice(self.body).ok()
    }

    pub fn pull_request(&self) -> Option<PullRequest> {
        let payload = self.payload()?;
        gitlab(&payload).or_else(|| github(&payload))
    }

    pub fn repository(&self) -> Option<String> {
        let payload = self.payload()?;
        text(&payload, "/repository/full_name")
            .or_else(|| text(&payload, "/project/path_with_namespace"))
    }

    pub fn skips_deployment(&self) -> bool {
        let Some(payload) = self.payload() else {
            return false;
        };
        let last = payload
            .get("commits")
            .and_then(Value::as_array)
            .and_then(|commits| commits.last())
            .and_then(|commit| text(commit, "/message"));
        let message = text(&payload, "/head_commit/message")
            .or_else(|| text(&payload, "/push/changes/0/new/target/message"))
            .or(last)
            .unwrap_or_default();
        asks_to_skip(&message)
    }
}
