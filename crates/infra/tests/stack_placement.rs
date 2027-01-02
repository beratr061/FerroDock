use std::process::{Command, Output};

const PLACE: &str = include_str!("../src/docker/place_stack.sh");
const IMAGE: &str = "busybox:1.37";

const FIRST_RELEASE: &str = "
mkdir -p /stack/compose/html /stack/compose/conf
cd /stack/compose
echo v1 > html/index.html
echo old > conf/removed.conf
touch html/.gitkeep
printf 'html\\nhtml/index.html\\nhtml/.gitkeep\\nconf\\nconf/removed.conf\\n' > .ferrodock.files
mkdir -p data/db && echo rows > data/db/table && chown -R 999:999 data
echo upload > html/upload.png && chown 33:33 html
";

const SECOND_RELEASE: &str = "
mkdir -p /stack/compose.next/html /stack/compose.next/conf
cd /stack/compose.next
echo v2 > html/index.html
touch html/.gitkeep
printf 'html\\nhtml/index.html\\nhtml/.gitkeep\\nconf\\n' > .ferrodock.files
";

fn docker_available() -> bool {
    Command::new("docker")
        .args(["run", "--rm", IMAGE, "true"])
        .status()
        .is_ok_and(|status| status.success())
}

fn scenario(
    setup: &[&str],
    (kept, trusted): (&str, bool),
    mounted: &[&str],
    check: &str,
) -> std::io::Result<Output> {
    let prepare = setup.join("\n");
    let script = format!(
        "set -e\n{prepare}\ninode=$(stat -c %i /stack/compose/data 2>/dev/null || true)\n\
         code=0; sh -c \"$PLACE\" place \"$@\" || code=$?\ncd /stack\n{check}"
    );
    Command::new("docker")
        .args(["run", "--rm", "--network", "none"])
        .args([
            "-e",
            &format!("PLACE={PLACE}"),
            "-e",
            &format!("KEPT={kept}"),
        ])
        .args(["-e", &format!("TRUSTED={trusted}"), IMAGE])
        .args(["sh", "-c", &script, "scenario"])
        .args(mounted)
        .output()
}

fn lines(output: &Output) -> Vec<String> {
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text.lines().map(str::to_owned).collect()
}

#[test]
fn a_new_release_replaces_tracked_files_and_keeps_container_data() -> std::io::Result<()> {
    if !docker_available() {
        return Ok(());
    }
    let output = scenario(
        &[FIRST_RELEASE, SECOND_RELEASE],
        ("", false),
        &["data", "html", "conf"],
        "echo $code
         cat compose/html/index.html compose/html/upload.png compose/data/db/table
         stat -c %u:%g compose/html compose/data
         [ \"$inode\" = \"$(stat -c %i compose/data)\" ] && echo same-inode
         [ -e compose/conf/removed.conf ] || echo removed
         [ -e compose.next ] || echo no-staging",
    )?;
    assert_eq!(
        lines(&output),
        [
            "0",
            "v2",
            "upload",
            "rows",
            "33:33",
            "999:999",
            "same-inode",
            "removed",
            "no-staging"
        ]
    );
    Ok(())
}

#[test]
fn a_link_planted_by_a_container_is_refused_before_anything_moves() -> std::io::Result<()> {
    if !docker_available() {
        return Ok(());
    }
    let plant = "ln -s /etc /stack/compose/data/escape";
    let check = "echo $code; cat compose/html/index.html; [ -d compose.next ] && echo staged";
    let refused = scenario(
        &[FIRST_RELEASE, plant, SECOND_RELEASE],
        ("", false),
        &["data/escape"],
        check,
    )?;
    assert_eq!(lines(&refused), ["3", "v1", "staged"]);
    let trusted = scenario(
        &[FIRST_RELEASE, plant, SECOND_RELEASE],
        ("", true),
        &["data/escape"],
        "echo $code; cat compose/html/index.html",
    )?;
    assert_eq!(lines(&trusted), ["0", "v2"]);
    Ok(())
}

#[test]
fn data_survives_a_release_that_never_started() -> std::io::Result<()> {
    if !docker_available() {
        return Ok(());
    }
    let interrupted = "mv /stack/compose /stack/compose.previous
        mkdir -p /stack/compose/html && echo broken > /stack/compose/html/index.html
        printf 'html\\nhtml/index.html\\n' > /stack/compose/.ferrodock.files";
    let output = scenario(
        &[FIRST_RELEASE, interrupted, SECOND_RELEASE],
        ("", false),
        &["data", "html"],
        "echo $code
         cat compose/html/index.html compose/html/upload.png compose/data/db/table
         ls -d compose.failed.* 2>/dev/null || echo no-leftovers",
    )?;
    assert_eq!(
        lines(&output),
        ["0", "v2", "upload", "rows", "no-leftovers"]
    );
    Ok(())
}

#[test]
fn an_unchanged_folder_stays_the_same_folder() -> std::io::Result<()> {
    if !docker_available() {
        return Ok(());
    }
    let output = scenario(
        &[
            FIRST_RELEASE,
            SECOND_RELEASE,
            "mkdir -p /stack/compose.next/data && echo fresh > /stack/compose.next/data/new",
        ],
        ("data", false),
        &["data"],
        "echo $code; cat compose/data/db/table
         [ \"$inode\" = \"$(stat -c %i compose/data)\" ] && echo same-inode
         [ -e compose/data/new ] || echo untouched",
    )?;
    assert_eq!(lines(&output), ["0", "rows", "same-inode", "untouched"]);
    Ok(())
}
