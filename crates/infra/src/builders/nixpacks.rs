use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use ferrodock_core::{AppError, AppResult};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use super::planner::{Plan, Tool, environment_flags, run_planner};
use super::{Pairs, Recipe, Workspace, write_recipe};
use crate::deploy_log::DeployLog;

const ASSETS: &str = ".nixpacks";
const PLAN_FILE: &str = "plan.json";
const TOOL: Tool = Tool {
    label: "Nixpacks 1.41.0",
    command: "nixpacks",
    amd64: (
        "https://github.com/railwayapp/nixpacks/releases/download/v1.41.0/nixpacks-v1.41.0-x86_64-unknown-linux-musl.tar.gz",
        "0f55de7874507b9cf7502113120bd96f2ab6979f78d10eaf2eb2ade9207b3af6",
    ),
    arm64: (
        "https://github.com/railwayapp/nixpacks/releases/download/v1.41.0/nixpacks-v1.41.0-aarch64-unknown-linux-musl.tar.gz",
        "912bd02dd2bb6f9c3a9ed965fe8a68b4aa318dc7a2546e2eca6f2806a894ba39",
    ),
    cache: "/tmp/nixpacks",
};

#[derive(Deserialize)]
struct PlanFile {
    #[serde(default)]
    variables: BTreeMap<String, String>,
}

fn with_secret_mounts(dockerfile: &str, secrets: &[(String, String)]) -> String {
    let mounts = secrets
        .iter()
        .fold("RUN ".to_owned(), |mut line, (key, _)| {
            let _ = write!(line, "--mount=type=secret,id={key},env={key} ");
            line
        });
    let instructions = dockerfile.replace(
        "
RUN ",
        &format!(
            "
{mounts}"
        ),
    );
    format!(
        "# syntax=docker/dockerfile:1
{instructions}"
    )
}

async fn planned_arguments(assets: &Path) -> AppResult<Pairs> {
    let path = assets.join(PLAN_FILE);
    let content = tokio::fs::read(&path).await.map_err(AppError::internal)?;
    let plan: PlanFile = serde_json::from_slice(&content)
        .map_err(|error| AppError::validation("IMAGE_BUILD_FAILED").with_source(error))?;
    tokio::fs::remove_file(&path)
        .await
        .map_err(AppError::internal)?;
    Ok(plan.variables.into_iter().collect())
}

pub async fn nixpacks(
    workspace: Workspace<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<Recipe> {
    let flags = environment_flags(workspace.arguments);
    let script = format!(
        "nixpacks plan /src --format json{flags} > /plan/{PLAN_FILE} \
         && nixpacks build /src --out /tree --cache-key {}{flags}",
        workspace.cache_key
    );
    let exported = format!("/plan/{PLAN_FILE} /tree/{ASSETS}");
    let assets = workspace.context.join(ASSETS);
    let plan = Plan {
        inputs: workspace.arguments,
        script: &script,
        exported: &exported,
        destination: &assets,
    };
    run_planner(&TOOL, plan, workspace, log, cancel).await?;
    let generated = tokio::fs::read_to_string(assets.join("Dockerfile"))
        .await
        .map_err(AppError::internal)?;
    let dockerfile = with_secret_mounts(&generated, workspace.secrets);
    Ok(Recipe {
        dockerfile: write_recipe(workspace.scratch, "nixpacks.Dockerfile", &dockerfile).await?,
        arguments: planned_arguments(&assets).await?,
        secrets: workspace.secrets.to_vec(),
        drops_labels: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_mounted_into_every_run_instruction() {
        let secrets = [("TOKEN".to_owned(), "t0ken".to_owned())];
        let source = "FROM base\nARG CI\nRUN --mount=type=cache,target=/a npm i\nCMD [\"x\"]\n";
        let document = with_secret_mounts(source, &secrets);
        assert!(document.contains(
            "RUN --mount=type=secret,id=TOKEN,env=TOKEN --mount=type=cache,target=/a npm i"
        ));
        assert!(document.contains("\nARG CI\n"));
        assert!(!document.contains("t0ken"));
    }
}
