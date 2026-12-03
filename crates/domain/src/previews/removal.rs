use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::jobs::{LOCAL_QUEUE, NewJob, queue_on};
use ferrodock_db::previews::{PREVIEW_REMOVAL_JOB, PreviewRecord};
use ferrodock_db::{ApplicationRepo, JobQueue, PreviewRepo};
use serde_json::json;

use super::report::{PreviewReporter, PreviewState};
use crate::applications::Runtime;

#[derive(Clone)]
pub struct PreviewRemover {
    pub previews: Arc<dyn PreviewRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub jobs: Arc<dyn JobQueue>,
    pub runtime: Runtime,
    pub reporter: PreviewReporter,
}

impl std::fmt::Debug for PreviewRemover {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PreviewRemover")
    }
}

impl PreviewRemover {
    pub async fn schedule(
        &self,
        organization_id: Id,
        application: &ApplicationRecord,
    ) -> AppResult<()> {
        self.previews.mark_removing(application.id).await?;
        for job in self.previews.active_jobs(application.id).await? {
            self.jobs.request_cancel(job).await?;
        }
        let job = NewJob {
            organization_id: Some(organization_id),
            kind: PREVIEW_REMOVAL_JOB.to_owned(),
            queue: queue_on(LOCAL_QUEUE, application.server_id),
            group_key: Some(application.id.to_string()),
            payload: json!({ "application_id": application.id }),
        };
        self.jobs.enqueue(job).await.map(|_| ())
    }

    pub async fn remove(&self, organization_id: Id, id: Id) -> AppResult<()> {
        if self.unwanted(id).await?.is_none() {
            return Ok(());
        }
        let Some(application) = self.applications.find(organization_id, id).await? else {
            return Ok(());
        };
        self.runtime.teardown(&application, true).await?;
        let Some(preview) = self.unwanted(id).await? else {
            return Ok(());
        };
        self.applications.delete(id).await?;
        self.reporter
            .announce(&application, &preview, (PreviewState::Removed, None))
            .await;
        Ok(())
    }

    async fn unwanted(&self, id: Id) -> AppResult<Option<PreviewRecord>> {
        let preview = self.previews.preview(id).await?;
        Ok(preview.filter(|preview| preview.removing))
    }
}
