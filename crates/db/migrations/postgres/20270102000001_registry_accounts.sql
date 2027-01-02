CREATE TABLE registry_accounts (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    server_id uuid REFERENCES servers (id) ON DELETE SET NULL,
    host text NOT NULL CHECK (char_length(host) BETWEEN 1 AND 260),
    username text NOT NULL CHECK (char_length(username) BETWEEN 1 AND 255),
    password_enc text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, host)
);

CREATE INDEX registry_accounts_server_idx ON registry_accounts (server_id);
