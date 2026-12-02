CREATE TABLE notification_channels (
    id uuid PRIMARY KEY,
    organization_id uuid NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name text NOT NULL,
    settings jsonb NOT NULL,
    secret_enc text,
    events text[] NOT NULL,
    locale text NOT NULL CHECK (locale IN ('en', 'tr')),
    enabled boolean NOT NULL,
    last_error_code text,
    last_sent_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (organization_id, name)
);

CREATE TABLE notification_throttles (
    key text PRIMARY KEY,
    sent_at timestamptz NOT NULL DEFAULT now()
);
