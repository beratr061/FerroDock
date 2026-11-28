CREATE TABLE application_workload (
    application_id uuid PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
    memory_limit_mb integer CHECK (memory_limit_mb BETWEEN 64 AND 1048576),
    cpu_limit_millis integer CHECK (cpu_limit_millis BETWEEN 50 AND 256000),
    stop_grace_seconds integer NOT NULL CHECK (stop_grace_seconds BETWEEN 1 AND 600),
    health_kind text CHECK (health_kind IN ('http', 'command')),
    health_target text CHECK (char_length(health_target) BETWEEN 1 AND 512),
    health_port integer CHECK (health_port BETWEEN 1 AND 65535),
    health_interval_seconds integer NOT NULL CHECK (health_interval_seconds BETWEEN 1 AND 3600),
    health_timeout_seconds integer NOT NULL CHECK (health_timeout_seconds BETWEEN 1 AND 600),
    health_retries integer NOT NULL CHECK (health_retries BETWEEN 1 AND 100),
    health_start_period_seconds integer NOT NULL CHECK (health_start_period_seconds BETWEEN 0 AND 3600),
    CHECK ((health_kind IS NULL) = (health_target IS NULL))
);
