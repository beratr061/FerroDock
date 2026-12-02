ALTER TABLE application_workload
    ADD COLUMN run_init boolean NOT NULL DEFAULT true,
    ADD COLUMN gpus boolean NOT NULL DEFAULT false,
    ADD COLUMN shm_size_mb integer CHECK (shm_size_mb BETWEEN 1 AND 65536),
    ADD COLUMN nofile_limit integer CHECK (nofile_limit BETWEEN 64 AND 1048576),
    ADD COLUMN extra_hosts text[] NOT NULL DEFAULT '{}',
    ADD COLUMN cap_add text[] NOT NULL DEFAULT '{}',
    ADD COLUMN cap_drop text[] NOT NULL DEFAULT '{}';

CREATE TABLE application_files (
    application_id uuid NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    path text NOT NULL,
    content_enc text NOT NULL,
    size_bytes integer NOT NULL CHECK (size_bytes >= 0),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (application_id, path)
);
