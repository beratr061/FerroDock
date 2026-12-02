ALTER TABLE applications
    DROP CONSTRAINT applications_build_kind_check,
    ADD CONSTRAINT applications_build_kind_check
        CHECK (build_kind IN ('dockerfile', 'compose', 'railpack', 'nixpacks', 'static')),
    ADD COLUMN build_options jsonb NOT NULL DEFAULT '{}';
