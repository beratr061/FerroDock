ALTER TABLE applications ADD COLUMN compose_content text;
ALTER TABLE applications DROP CONSTRAINT applications_source_kind_check;
ALTER TABLE applications DROP CONSTRAINT applications_check;
ALTER TABLE applications ADD CONSTRAINT applications_source_kind_check
    CHECK (source_kind IN ('git', 'image', 'compose'));
ALTER TABLE applications ADD CONSTRAINT applications_source_check CHECK (
    (source_kind = 'git' AND git_url IS NOT NULL AND git_branch IS NOT NULL
        AND build_kind IS NOT NULL AND build_path IS NOT NULL
        AND build_context IS NOT NULL AND image IS NULL AND compose_content IS NULL)
    OR (source_kind = 'image' AND image IS NOT NULL AND git_url IS NULL AND compose_content IS NULL)
    OR (source_kind = 'compose' AND compose_content IS NOT NULL AND git_url IS NULL AND image IS NULL)
);

ALTER TABLE domains ADD COLUMN maintenance boolean NOT NULL DEFAULT false;

CREATE TABLE application_tags (
    application_id uuid NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
    name text NOT NULL,
    PRIMARY KEY (application_id, name)
);
CREATE INDEX application_tags_name_idx ON application_tags (name);
