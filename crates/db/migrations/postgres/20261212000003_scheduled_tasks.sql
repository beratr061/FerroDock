CREATE TABLE scheduled_tasks (
    id uuid PRIMARY KEY,
    application_id uuid NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    name text NOT NULL,
    command text NOT NULL,
    service text,
    schedule text NOT NULL,
    timezone text NOT NULL,
    timeout_seconds integer NOT NULL CHECK (timeout_seconds BETWEEN 1 AND 86400),
    enabled boolean NOT NULL,
    next_run_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (application_id, name)
);

CREATE INDEX scheduled_tasks_due ON scheduled_tasks (next_run_at) WHERE enabled;

CREATE TABLE scheduled_task_runs (
    id uuid PRIMARY KEY,
    task_id uuid NOT NULL REFERENCES scheduled_tasks (id) ON DELETE CASCADE,
    job_id uuid NOT NULL UNIQUE REFERENCES jobs (id) ON DELETE CASCADE,
    trigger text NOT NULL CHECK (trigger IN ('schedule', 'manual')),
    exit_code integer,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX scheduled_task_runs_recent ON scheduled_task_runs (task_id, created_at DESC);
