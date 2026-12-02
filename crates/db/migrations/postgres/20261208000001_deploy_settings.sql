CREATE TABLE application_deploy_settings (
    application_id uuid PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
    watch_paths text[] NOT NULL DEFAULT '{}' CHECK (cardinality(watch_paths) <= 50),
    pre_deploy_command text CHECK (char_length(pre_deploy_command) BETWEEN 1 AND 2000),
    post_deploy_command text CHECK (char_length(post_deploy_command) BETWEEN 1 AND 2000),
    drain_seconds integer NOT NULL CHECK (drain_seconds BETWEEN 0 AND 300)
);
