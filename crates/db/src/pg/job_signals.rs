use ferrodock_core::AppResult;
use sqlx::postgres::PgListener;

use super::{PgStore, db_error};

#[derive(Debug)]
pub struct JobSignals {
    listener: PgListener,
}

impl JobSignals {
    pub async fn next(&mut self) -> AppResult<String> {
        self.listener
            .recv()
            .await
            .map(|notification| notification.payload().to_owned())
            .map_err(db_error)
    }
}

impl PgStore {
    pub async fn job_signals(&self) -> AppResult<JobSignals> {
        let mut listener = PgListener::connect_with(&self.pool)
            .await
            .map_err(db_error)?;
        listener.listen("ferrodock_jobs").await.map_err(db_error)?;
        Ok(JobSignals { listener })
    }
}
