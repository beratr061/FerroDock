use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct OpenSessionRecord {
    pub id: Id,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: OffsetDateTime,
    pub last_seen_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewEmail {
    pub email: String,
    pub email_normalized: String,
}

#[async_trait]
pub trait AccountRepo: Send + Sync + 'static {
    async fn rename(&self, user_id: Id, name: &str) -> AppResult<()>;
    async fn change_email(&self, user_id: Id, email: NewEmail) -> AppResult<()>;
    async fn replace_password(
        &self,
        user_id: Id,
        password_hash: &str,
        kept_session: Option<Id>,
    ) -> AppResult<()>;
    async fn open_sessions(
        &self,
        user_id: Id,
        now: OffsetDateTime,
    ) -> AppResult<Vec<OpenSessionRecord>>;
    async fn end_session(&self, user_id: Id, id: Id) -> AppResult<bool>;
    async fn end_other_sessions(&self, user_id: Id, kept_session: Id) -> AppResult<()>;
}
