CREATE TABLE application_git_credentials (
    application_id uuid PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
    username text NOT NULL CHECK (char_length(username) BETWEEN 1 AND 100),
    token_enc text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
