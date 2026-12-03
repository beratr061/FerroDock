use std::fmt::Write;
use std::path::Path;

use ferrodock_core::AppResult;
use tokio_util::sync::CancellationToken;

use super::{Workspace, digest_pairs, write_recipe};
use crate::deploy_log::DeployLog;
use crate::docker::{BuildOutput, ImageBuild, build_image, secret_variable};

const PLANNER_BASE: &str = "alpine:3.24";
const DOCKERFILE: &str = "plan.Dockerfile";

pub struct Tool {
    pub label: &'static str,
    pub command: &'static str,
    pub amd64: (&'static str, &'static str),
    pub arm64: (&'static str, &'static str),
    pub cache: &'static str,
}

pub struct Plan<'a> {
    pub inputs: &'a [(String, String)],
    pub script: &'a str,
    pub exported: &'a str,
    pub destination: &'a Path,
}

pub fn environment_flags(inputs: &[(String, String)]) -> String {
    inputs
        .iter()
        .enumerate()
        .fold(String::new(), |mut flags, (index, (key, _))| {
            let _ = write!(flags, " --env \"{key}=${}\"", secret_variable(index));
            flags
        })
}

fn secret_mounts(count: usize) -> String {
    (0..count).fold(String::new(), |mut mounts, index| {
        let variable = secret_variable(index);
        let _ = write!(mounts, "--mount=type=secret,id={variable},env={variable} ");
        mounts
    })
}

fn render(tool: &Tool, plan: &Plan<'_>) -> String {
    let Tool {
        command,
        amd64,
        arm64,
        cache,
        ..
    } = tool;
    let mounts = secret_mounts(plan.inputs.len());
    let script = plan.script;
    let exported = plan.exported;
    format!(
        "# syntax=docker/dockerfile:1\n\
         FROM scratch AS tool-amd64\n\
         ADD --checksum=sha256:{} {} /tool.tar.gz\n\
         FROM scratch AS tool-arm64\n\
         ADD --checksum=sha256:{} {} /tool.tar.gz\n\
         ARG TARGETARCH\n\
         FROM tool-${{TARGETARCH}} AS tool\n\
         FROM {PLANNER_BASE} AS plan\n\
         COPY --from=tool /tool.tar.gz /tmp/tool.tar.gz\n\
         RUN tar -xzf /tmp/tool.tar.gz -C /usr/local/bin {command}\n\
         COPY . /src\n\
         ARG FD_INPUTS\n\
         RUN --mount=type=cache,target={cache} {mounts}mkdir /plan && {script}\n\
         FROM scratch\n\
         COPY --from=plan {exported} /\n",
        amd64.1, amd64.0, arm64.1, arm64.0
    )
}

pub async fn run_planner(
    tool: &Tool,
    plan: Plan<'_>,
    workspace: Workspace<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<()> {
    log.step(&format!("Planning the build with {}", tool.label))
        .await;
    let dockerfile = write_recipe(workspace.scratch, DOCKERFILE, &render(tool, &plan)).await?;
    write_recipe(workspace.scratch, &format!("{DOCKERFILE}.dockerignore"), "").await?;
    let secrets: Vec<(String, String)> = plan
        .inputs
        .iter()
        .enumerate()
        .map(|(index, (_, value))| (secret_variable(index), value.clone()))
        .collect();
    let build = ImageBuild {
        dockerfile: &dockerfile,
        context: workspace.context,
        output: BuildOutput::Directory(plan.destination),
        target: None,
        arguments: &[("FD_INPUTS".to_owned(), digest_pairs(plan.inputs))],
        secrets: &secrets,
        fresh: workspace.fresh,
    };
    build_image(workspace.docker, build, log, cancel).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_inputs_are_mounted_and_never_written() {
        let tool = Tool {
            label: "Tool 1",
            command: "tool",
            amd64: ("https://example.com/amd64", "aa"),
            arm64: ("https://example.com/arm64", "bb"),
            cache: "/tmp/tool",
        };
        let inputs = [("TOKEN".to_owned(), "t0ken\"; rm -rf /".to_owned())];
        let script = format!("tool plan{}", environment_flags(&inputs));
        let plan = Plan {
            inputs: &inputs,
            script: &script,
            exported: "/plan",
            destination: Path::new("out"),
        };
        let document = render(&tool, &plan);
        assert!(
            document.contains("--mount=type=secret,id=FD_BUILD_SECRET_0,env=FD_BUILD_SECRET_0")
        );
        assert!(document.contains("--env \"TOKEN=$FD_BUILD_SECRET_0\""));
        assert!(document.contains("ADD --checksum=sha256:bb https://example.com/arm64"));
        assert!(!document.contains("t0ken"));
    }
}
