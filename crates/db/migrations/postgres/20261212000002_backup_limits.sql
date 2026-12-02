ALTER TABLE backup_policies
    ADD COLUMN keep_days integer CHECK (keep_days BETWEEN 1 AND 3650),
    ADD COLUMN max_total_mb integer CHECK (max_total_mb >= 1);
