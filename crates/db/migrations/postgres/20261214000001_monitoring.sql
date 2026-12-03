CREATE TABLE monitoring_settings (
    server_id uuid REFERENCES servers (id) ON DELETE CASCADE,
    enabled boolean NOT NULL,
    cpu_percent integer CHECK (cpu_percent BETWEEN 50 AND 99),
    memory_percent integer CHECK (memory_percent BETWEEN 50 AND 99),
    disk_percent integer CHECK (disk_percent BETWEEN 50 AND 99),
    UNIQUE NULLS NOT DISTINCT (server_id)
);

CREATE TABLE server_readings (
    server_id uuid REFERENCES servers (id) ON DELETE CASCADE,
    taken_at timestamptz NOT NULL,
    cpu_percent real NOT NULL,
    memory_used bigint NOT NULL,
    memory_total bigint NOT NULL,
    disk_used bigint NOT NULL,
    disk_total bigint NOT NULL,
    received_per_second bigint,
    sent_per_second bigint
);
CREATE INDEX server_readings_recent ON server_readings (server_id, taken_at);

ALTER TABLE applications
    ADD COLUMN request_log boolean NOT NULL DEFAULT false;
