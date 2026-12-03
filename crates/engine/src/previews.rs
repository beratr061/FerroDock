use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::jobs::JobRecord;
use ferrodock_domain::previews::{PREVIEW_REMOVAL_JOB, PreviewRemover};
use tokio_util::sync::CancellationToken;

use crate::jobs::{JobHandler, payload_id};

#[derive(Debug)]
pub struct PreviewRemovalHandler(pub PreviewRemover);

#[async_trait]
impl JobHandler for PreviewRemovalHandler {
    fn kind(&self) -> &'static str {
        PREVIEW_REMOVAL_JOB
    }

    async fn run(&self, job: &JobRecord, _cancel: CancellationToken) -> AppResult<()> {
        let organization_id = job
            .organization_id
            .ok_or_else(|| AppError::validation("JOB_PAYLOAD_INVALID"))?;
        let application_id = payload_id(job, "application_id")?;
        self.0.remove(organization_id, application_id).await
    }
}
