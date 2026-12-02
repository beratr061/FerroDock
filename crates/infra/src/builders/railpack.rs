use ferrodock_core::AppResult;
use tokio_util::sync::CancellationToken;

use super::planner::{Plan, Tool, environment_flags, run_planner};
use super::{Pairs, Recipe, Workspace, digest_pairs};
use crate::deploy_log::DeployLog;

const PLAN_FILE: &str = "railpack-plan.json";
const FRONTEND: &str = "ghcr.io/railwayapp/railpack-frontend:v0.44.0@sha256:ca7b4f62a572e1910cf51dc181bd5b51111a07efe6604f80536e16a9923ffae2";
const TOOL: Tool = Tool {
    label: "Railpack 0.44.0",
    command: "railpack",
    amd64: (
        "https://github.com/railwayapp/railpack/releases/download/v0.44.0/railpack-v0.44.0-x86_64-unknown-linux-musl.tar.gz",
        "50b55b6762321c4eb2a2b8850ea0ffcb70b3250f1a2b15519b4901b17ce09411",
    ),
    arm64: (
        "https://github.com/railwayapp/railpack/releases/download/v0.44.0/railpack-v0.44.0-arm64-unknown-linux-musl.tar.gz",
        "8f0d88077cf903faeaa463db192221900609f5d7c89d9430d9c3a0800479d18f",
    ),
    cache: "/tmp/railpack",
};

fn frontend_arguments(cache_key: &str, inputs: &Pairs) -> Pairs {
    [
        ("BUILDKIT_SYNTAX", FRONTEND.to_owned()),
        ("cache-key", cache_key.to_owned()),
        ("secrets-hash", digest_pairs(inputs)),
    ]
    .map(|(key, value)| (key.to_owned(), value))
    .to_vec()
}

pub async fn railpack(
    workspace: Workspace<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<Recipe> {
    let inputs = [workspace.arguments, workspace.secrets].concat();
    let script = format!(
        "railpack prepare /src --plan-out /plan/{PLAN_FILE}{}",
        environment_flags(&inputs)
    );
    let plan = Plan {
        inputs: &inputs,
        script: &script,
        exported: "/plan",
        destination: workspace.scratch,
    };
    run_planner(&TOOL, plan, workspace, log, cancel).await?;
    Ok(Recipe {
        dockerfile: workspace.scratch.join(PLAN_FILE),
        arguments: frontend_arguments(workspace.cache_key, &inputs),
        secrets: inputs,
        drops_labels: true,
    })
}
