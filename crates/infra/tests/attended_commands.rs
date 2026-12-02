use std::process::Command;
use std::time::Duration;

use ferrodock_core::{AppResult, Id};
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::{AttendedCommand, AttendedEnd, DockerEngine};
use tokio_util::sync::CancellationToken;

const NAME: &str = "ferrodock-test-attended";

struct Removed;

impl Drop for Removed {
    fn drop(&mut self) {
        let _ = Command::new("docker").args(["rm", "-f", NAME]).output();
    }
}

fn started() -> bool {
    let _ = Command::new("docker").args(["rm", "-f", NAME]).output();
    Command::new("docker")
        .args(["run", "-d", "--name", NAME, "alpine:3.22", "sleep", "300"])
        .status()
        .is_ok_and(|status| status.success())
}

fn processes() -> String {
    Command::new("docker")
        .args(["exec", NAME, "ps", "-o", "args"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_timed_out_command_leaves_no_process_behind() -> AppResult<()> {
    if !started() {
        return Ok(());
    }
    let _removed = Removed;
    let docker = DockerEngine::connect_local()?;
    let logs = DeployLogs::new(std::env::temp_dir().join(format!("fd-attended-{}", Id::new())));
    let cancel = CancellationToken::new();
    let run = async |script: &str, seconds: u64| -> AppResult<(AttendedEnd, String)> {
        let run_id = Id::new();
        let log = logs.open(run_id).await?;
        let command = AttendedCommand {
            container: NAME,
            script,
            run_id,
            timeout: Duration::from_secs(seconds),
        };
        let end = docker.run_attended(command, &log, &cancel).await?;
        Ok((end, logs.read(run_id, 0).await?.text))
    };

    let (end, output) = run("echo out; echo err >&2; exit 3", 20).await?;
    assert_eq!(end, AttendedEnd::Exited(3));
    assert_eq!(output, "out\nerr\n");

    let (end, _) = run("(trap '' TERM; sleep 271) & sleep 272", 1).await?;
    assert_eq!(end, AttendedEnd::TimedOut);
    let left = processes();
    assert!(left.contains("sleep 300"), "{left}");
    assert!(!left.contains("sleep 27"), "{left}");
    Ok(())
}
