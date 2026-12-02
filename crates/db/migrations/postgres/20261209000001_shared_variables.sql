ALTER TABLE application_variables
    ADD COLUMN scope text NOT NULL DEFAULT 'runtime' CHECK (scope IN ('runtime', 'build', 'all'));

CREATE TABLE shared_variables (
    id uuid PRIMARY KEY,
    organization_id uuid REFERENCES organizations (id) ON DELETE CASCADE,
    project_id uuid REFERENCES projects (id) ON DELETE CASCADE,
    environment_id uuid REFERENCES environments (id) ON DELETE CASCADE,
    key text NOT NULL,
    value_enc text NOT NULL,
    secret boolean NOT NULL DEFAULT false,
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(organization_id, project_id, environment_id) = 1),
    UNIQUE NULLS NOT DISTINCT (organization_id, project_id, environment_id, key)
);

CREATE INDEX shared_variables_project_idx ON shared_variables (project_id);
CREATE INDEX shared_variables_environment_idx ON shared_variables (environment_id);
