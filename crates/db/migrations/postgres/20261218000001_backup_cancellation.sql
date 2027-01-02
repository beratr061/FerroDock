ALTER TABLE backup_runs DROP CONSTRAINT backup_runs_status_check;

ALTER TABLE backup_runs ADD CONSTRAINT backup_runs_status_check
    CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'cancelled'));
