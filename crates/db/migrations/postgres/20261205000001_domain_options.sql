ALTER TABLE domains
    ADD COLUMN strip_prefix boolean NOT NULL DEFAULT false,
    ADD COLUMN redirect_www boolean NOT NULL DEFAULT false,
    ADD COLUMN enabled boolean NOT NULL DEFAULT true,
    ADD COLUMN certificate text NOT NULL DEFAULT 'letsencrypt' CHECK (certificate IN ('letsencrypt', 'external'));
