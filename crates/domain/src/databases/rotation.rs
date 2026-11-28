use ferrodock_core::{AppError, AppResult, Id};
use zeroize::Zeroizing;

use super::drivers::driver;
use super::model::Database;
use super::service::DatabaseService;
use super::validate::random_password;
use crate::audit::Actor;
use crate::auth::Role;

impl DatabaseService {
    pub async fn rotate_password(&self, actor: Actor<'_>, id: Id) -> AppResult<Database> {
        actor.principal.require(Role::Developer)?;
        let record = self.owned(actor.principal, id).await?;
        let engine = driver(&record.engine)?;
        let password = Zeroizing::new(random_password());
        if let Some(script) = engine.password_change_script() {
            let container = self
                .parts
                .docker
                .database_containers(Some(&id.to_string()))
                .await?
                .into_iter()
                .find(|container| container.running)
                .ok_or_else(|| AppError::conflict("DATABASE_NOT_RUNNING"))?;
            self.parts
                .docker
                .run_with_secret(
                    &container.id,
                    &script,
                    &password,
                    "DATABASE_PASSWORD_CHANGE_FAILED",
                )
                .await?;
        }
        let sealed = self.parts.secrets.encrypt(password.as_bytes())?;
        self.parts.repo.set_password(id, &sealed).await?;
        self.changed(actor, "database.password_rotated", &record)
            .await;
        self.enqueue_deploy(actor.principal, id).await?;
        self.get(actor.principal, id).await
    }
}
