ALTER TABLE organizations
    ADD COLUMN owns_panel boolean NOT NULL DEFAULT false;

UPDATE organizations SET owns_panel = true
WHERE id = (SELECT id FROM organizations ORDER BY created_at, id LIMIT 1);

CREATE UNIQUE INDEX organizations_panel_idx ON organizations (owns_panel) WHERE owns_panel;

ALTER TABLE org_members
    ADD COLUMN all_projects boolean NOT NULL DEFAULT true;

CREATE TABLE member_projects (
    organization_id uuid NOT NULL,
    user_id uuid NOT NULL,
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    PRIMARY KEY (organization_id, user_id, project_id),
    FOREIGN KEY (organization_id, user_id)
        REFERENCES org_members (organization_id, user_id) ON DELETE CASCADE
);

CREATE INDEX member_projects_project_idx ON member_projects (project_id);

CREATE TABLE invitations (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    email text NOT NULL,
    email_normalized text NOT NULL,
    role text NOT NULL CHECK (role IN ('owner', 'admin', 'developer', 'viewer')),
    all_projects boolean NOT NULL,
    project_ids uuid[] NOT NULL,
    token_hash bytea NOT NULL UNIQUE,
    invited_by uuid REFERENCES users (id) ON DELETE SET NULL,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, email_normalized)
);

ALTER TABLE sessions
    ADD COLUMN confirmed_at timestamptz;

ALTER TABLE api_keys
    ADD COLUMN role text CHECK (role IN ('owner', 'admin', 'developer', 'viewer'));

UPDATE api_keys
SET role = COALESCE(scopes[1], 'viewer'),
    scopes = ARRAY['read', 'read:sensitive', 'deploy', 'write', 'delete'];

ALTER TABLE api_keys
    ALTER COLUMN role SET NOT NULL;
