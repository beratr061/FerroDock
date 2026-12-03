ALTER TABLE scheduled_tasks
    ALTER COLUMN application_id DROP NOT NULL,
    ADD COLUMN organization_id uuid REFERENCES organizations (id) ON DELETE CASCADE,
    ADD COLUMN server_id uuid REFERENCES servers (id) ON DELETE CASCADE,
    ADD CONSTRAINT scheduled_tasks_owner
        CHECK ((application_id IS NULL) <> (organization_id IS NULL)),
    ADD CONSTRAINT scheduled_tasks_server
        CHECK (server_id IS NULL OR application_id IS NULL);

CREATE UNIQUE INDEX scheduled_tasks_server_name
    ON scheduled_tasks (organization_id, server_id, name)
    NULLS NOT DISTINCT WHERE application_id IS NULL;
