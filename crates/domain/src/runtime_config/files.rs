use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::runtime_config::{FileRecord, NewFile};
use serde_json::json;
use time::OffsetDateTime;

use super::paths::container_path;
use super::service::RuntimeConfigService;
use super::validate::MAX_ENTRIES;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::domains::is_compose;

const MAX_FILE_BYTES: usize = 256 * 1024;
const MANAGED_PATHS: [&str; 5] = ["/proc", "/sys", "/dev", "/etc/resolv.conf", "/etc/hosts"];

#[derive(Debug, Clone)]
pub struct ApplicationFile {
    pub path: String,
    pub size_bytes: i32,
    pub updated_at: OffsetDateTime,
}

impl From<FileRecord> for ApplicationFile {
    fn from(record: FileRecord) -> Self {
        Self {
            path: record.path,
            size_bytes: record.size_bytes,
            updated_at: record.updated_at,
        }
    }
}

fn file_path(path: &str) -> AppResult<String> {
    let path = container_path(path)?;
    let managed = MANAGED_PATHS
        .iter()
        .any(|root| path == *root || path.starts_with(&format!("{root}/")));
    if managed || path.ends_with(char::is_whitespace) {
        return Err(AppError::validation("RUNTIME_MOUNT_TARGET_INVALID").with_param("path", path));
    }
    Ok(path)
}

impl RuntimeConfigService {
    pub async fn files(&self, principal: &Principal, id: Id) -> AppResult<Vec<ApplicationFile>> {
        self.owned(principal, id).await?;
        let files = self.configs.files(id).await?;
        Ok(files.into_iter().map(Into::into).collect())
    }

    pub async fn read_file(&self, actor: Actor<'_>, id: Id, path: &str) -> AppResult<String> {
        actor.principal.require(Role::Developer)?;
        self.owned(actor.principal, id).await?;
        let file = self
            .configs
            .files(id)
            .await?
            .into_iter()
            .find(|file| file.path == path)
            .ok_or_else(|| AppError::not_found("FILE_NOT_FOUND"))?;
        let content = self.secrets.decrypt(&file.content_enc)?;
        self.audit
            .change(actor, "runtime.file_read", id, json!({ "path": path }))
            .await;
        String::from_utf8(content.to_vec()).map_err(|_| AppError::validation("SECRET_CORRUPTED"))
    }

    pub async fn save_file(
        &self,
        actor: Actor<'_>,
        id: Id,
        path: &str,
        content: &str,
    ) -> AppResult<Vec<ApplicationFile>> {
        actor.principal.require(Role::Developer)?;
        let application = self.owned(actor.principal, id).await?;
        if is_compose(&application) {
            return Err(AppError::validation("RUNTIME_COMPOSE_UNSUPPORTED"));
        }
        let path = file_path(path)?;
        if content.len() > MAX_FILE_BYTES {
            return Err(AppError::validation("FILE_TOO_LARGE").with_param("max", MAX_FILE_BYTES));
        }
        let existing = self.configs.files(id).await?;
        let replaces = existing.iter().any(|file| file.path == path);
        if !replaces && existing.len() >= MAX_ENTRIES {
            return Err(AppError::validation("RUNTIME_TOO_MANY").with_param("max", MAX_ENTRIES));
        }
        let file = NewFile {
            content_enc: self.secrets.encrypt(content.as_bytes())?,
            size_bytes: i32::try_from(content.len()).map_err(AppError::internal)?,
            path: path.clone(),
        };
        self.configs.save_file(id, file).await?;
        self.audit
            .change(actor, "runtime.file_saved", id, json!({ "path": path }))
            .await;
        self.files(actor.principal, id).await
    }

    pub async fn delete_file(&self, actor: Actor<'_>, id: Id, path: &str) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        self.owned(actor.principal, id).await?;
        if !self.configs.delete_file(id, path).await? {
            return Err(AppError::not_found("FILE_NOT_FOUND"));
        }
        self.audit
            .change(actor, "runtime.file_deleted", id, json!({ "path": path }))
            .await;
        Ok(())
    }
}
