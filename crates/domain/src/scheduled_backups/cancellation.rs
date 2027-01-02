use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::backups::RunOutcome;
use ferrodock_db::jobs::CancelResult;
use serde_json::json;

use super::service::ScheduledBackupService;
use super::targets::{describe, resource_id};
use crate::audit::Actor;
use crate::auth::Role;

impl ScheduledBackupService {
    pub async fn cancel_backup(&self, actor: Actor<'_>, run_id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let not_found = || AppError::not_found("BACKUP_NOT_FOUND");
        let finished = || AppError::conflict("BACKUP_NOT_CANCELLABLE");
        let runs = &self.parts.runs;
        let run = runs.run(run_id).await?.ok_or_else(not_found)?;
        self.authorize(actor.principal, &run.target)
            .await
            .map_err(|_| not_found())?;
        if run.operation != "backup" {
            return Err(finished());
        }
        let job = runs.active_job_of_run(run_id).await?.ok_or_else(finished)?;
        match self.parts.jobs.request_cancel(job).await? {
            CancelResult::Cancelled => runs.finish_run(run_id, RunOutcome::cancelled()).await?,
            CancelResult::Requested => {}
            CancelResult::NotCancellable => return Err(finished()),
        }
        let mut metadata = describe(&run.target);
        metadata["run_id"] = json!(run_id);
        self.parts
            .audit
            .change(
                actor,
                "backup.cancelled",
                resource_id(&run.target),
                metadata,
            )
            .await;
        Ok(())
    }
}
