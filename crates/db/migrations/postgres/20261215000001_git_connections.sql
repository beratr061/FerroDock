CREATE TABLE git_connections (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('github', 'gitlab', 'gitea')),
    name text NOT NULL,
    base_url text NOT NULL,
    app_url text,
    credentials_enc text NOT NULL,
    webhook_secret_enc text NOT NULL,
    last_delivery_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, name)
);

CREATE TABLE github_app_setups (
    connection_id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    state_hash text NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL
);

ALTER TABLE applications
    ADD COLUMN git_connection_id uuid REFERENCES git_connections (id) ON DELETE SET NULL,
    ADD COLUMN preview_of uuid REFERENCES applications (id) ON DELETE CASCADE;

CREATE INDEX applications_git_connection_idx ON applications (git_connection_id);
CREATE INDEX applications_preview_of_idx ON applications (preview_of);

ALTER TABLE application_deploy_settings
    ADD COLUMN trigger_on text NOT NULL DEFAULT 'push'
        CHECK (trigger_on IN ('push', 'tag', 'manual')),
    ADD COLUMN tag_pattern text CHECK (char_length(tag_pattern) BETWEEN 1 AND 200),
    ADD CHECK (trigger_on <> 'tag' OR tag_pattern IS NOT NULL);

ALTER TABLE deployments ADD COLUMN git_tag text;

CREATE TABLE preview_settings (
    application_id uuid PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
    enabled boolean NOT NULL,
    host_pattern text CHECK (char_length(host_pattern) BETWEEN 1 AND 253),
    container_port integer NOT NULL CHECK (container_port BETWEEN 1 AND 65535),
    service text,
    https boolean NOT NULL,
    max_previews integer NOT NULL CHECK (max_previews BETWEEN 1 AND 50),
    required_label text CHECK (char_length(required_label) BETWEEN 1 AND 100)
);

CREATE TABLE application_previews (
    application_id uuid PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
    parent_id uuid NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    number bigint NOT NULL,
    title text NOT NULL,
    web_url text NOT NULL,
    commit_sha text NOT NULL,
    comment_id text,
    removing boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (parent_id, number)
);

ALTER TABLE application_variables
    ADD COLUMN preview boolean NOT NULL DEFAULT false,
    DROP CONSTRAINT application_variables_pkey,
    ADD PRIMARY KEY (application_id, preview, key);
