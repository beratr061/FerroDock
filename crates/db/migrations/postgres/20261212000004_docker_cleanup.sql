CREATE TABLE cleanup_settings (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    enabled boolean NOT NULL,
    schedule text NOT NULL,
    timezone text NOT NULL,
    scopes text[] NOT NULL,
    disk_percent integer NOT NULL CHECK (disk_percent BETWEEN 50 AND 99),
    clean_when_full boolean NOT NULL,
    next_run_at timestamptz NOT NULL
);

CREATE TABLE cleanup_runs (
    id uuid PRIMARY KEY,
    job_id uuid NOT NULL UNIQUE REFERENCES jobs (id) ON DELETE CASCADE,
    trigger text NOT NULL CHECK (trigger IN ('schedule', 'manual', 'disk')),
    scopes text[] NOT NULL,
    reclaimed_bytes bigint,
    created_at timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE application_deploy_settings
    ADD COLUMN kept_images integer NOT NULL DEFAULT 5 CHECK (kept_images BETWEEN 1 AND 50);
