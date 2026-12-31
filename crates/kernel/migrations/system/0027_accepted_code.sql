-- The code of the modules of a tenant that an administrator accepted for its
-- production, and what they let it do. It is here, and not with the settings:
-- nothing that is done to the database of the tenant can accept anything, and
-- going back to a backup forgets nothing.
CREATE TABLE system.accepted_code (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The setting that has the code, and its name then: it may be gone since.
    code_id     uuid NOT NULL,
    labels      jsonb NOT NULL,
    -- SHA-256 of all its files.
    fingerprint text NOT NULL CHECK (fingerprint ~ '^[0-9a-f]{64}$'),
    -- Keys of what it may do.
    rights      text[] NOT NULL,
    -- What it was put in production with.
    version_id  uuid NOT NULL,
    accepted_by text NOT NULL DEFAULT system.current_actor(),
    accepted_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (tenant_id, version_id) REFERENCES system.settings_versions (tenant_id, id)
);
CREATE INDEX ON system.accepted_code (tenant_id, code_id, fingerprint);
SELECT system.protect_table('system.accepted_code');
SELECT system.track_table('system.accepted_code');
