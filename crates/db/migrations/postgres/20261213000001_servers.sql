CREATE TABLE ssh_keys (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name text NOT NULL,
    public_key text NOT NULL,
    private_enc text NOT NULL,
    last_used_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, name)
);

CREATE TABLE servers (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name text NOT NULL,
    host text NOT NULL,
    port integer NOT NULL CHECK (port BETWEEN 1 AND 65535),
    username text NOT NULL,
    ssh_key_id uuid NOT NULL REFERENCES ssh_keys (id) ON DELETE RESTRICT,
    host_key text,
    address text,
    status text NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'preparing', 'ready', 'failed')),
    error_code text,
    report jsonb,
    proxy_enabled boolean NOT NULL DEFAULT true,
    terminal_enabled boolean NOT NULL DEFAULT false,
    checked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, name)
);

CREATE TABLE panel_host (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    terminal_enabled boolean NOT NULL
);

ALTER TABLE applications
    ADD COLUMN server_id uuid REFERENCES servers (id) ON DELETE CASCADE;
CREATE INDEX applications_server ON applications (server_id);

ALTER TABLE databases
    ADD COLUMN server_id uuid REFERENCES servers (id) ON DELETE CASCADE,
    DROP CONSTRAINT databases_external_port_key;
CREATE UNIQUE INDEX databases_server_port ON databases (server_id, external_port)
    NULLS NOT DISTINCT WHERE external_port IS NOT NULL;

ALTER TABLE application_ports
    ADD COLUMN server_id uuid REFERENCES servers (id) ON DELETE CASCADE,
    DROP CONSTRAINT application_ports_pkey,
    ADD PRIMARY KEY (application_id, published_port, protocol);
CREATE UNIQUE INDEX application_ports_server_port
    ON application_ports (server_id, published_port, protocol) NULLS NOT DISTINCT;
