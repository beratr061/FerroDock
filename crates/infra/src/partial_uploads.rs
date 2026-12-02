use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const ABANDONED_AFTER: Duration = Duration::from_hours(48);

fn is_partial(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once(".fdenc#"))
        .is_some_and(|(_, id)| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
}

fn is_abandoned(entry: &std::fs::DirEntry, now: SystemTime) -> bool {
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    modified
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .is_some_and(|age| age >= ABANDONED_AFTER)
}

fn sweep(root: &Path, now: SystemTime) -> usize {
    let mut pending: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut removed = 0;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(path);
            } else if is_partial(&path) && is_abandoned(&entry, now) {
                removed += usize::from(std::fs::remove_file(path).is_ok());
            }
        }
    }
    removed
}

pub async fn remove_abandoned_uploads(root: PathBuf) -> usize {
    tokio::task::spawn_blocking(move || sweep(&root, SystemTime::now()))
        .await
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_staging_files_are_removed() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("fd-partial-{}", ferrodock_core::Id::new()));
        let nested = root.join("org").join("db");
        std::fs::create_dir_all(&nested)?;
        for name in ["a.pgdump.fdenc", "b.pgdump.fdenc#1", "notes#1"] {
            std::fs::write(nested.join(name), "x")?;
        }
        assert_eq!(sweep(&root, SystemTime::now()), 0);
        assert_eq!(sweep(&root, SystemTime::now() + ABANDONED_AFTER * 2), 1);
        assert!(nested.join("a.pgdump.fdenc").exists() && nested.join("notes#1").exists());
        std::fs::remove_dir_all(root)
    }
}
