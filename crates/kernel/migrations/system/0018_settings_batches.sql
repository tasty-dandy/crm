-- The settings of a copy are changed in batches, that belong to its production
-- as the versions do. One may stay open for days.
CREATE TABLE system.settings_batches (
    id             uuid PRIMARY KEY,
    tenant_id      uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The copy, its name when it was opened, and the version that it had.
    environment_id uuid NOT NULL REFERENCES system.tenants (id),
    environment    text NOT NULL,
    base_id        uuid NOT NULL,
    opened_by      text NOT NULL DEFAULT system.current_actor(),
    opened_at      timestamptz NOT NULL DEFAULT now(),
    closed_at      timestamptz,
    -- What it became. NULL if nothing changed, or if it was given up.
    version_id     uuid,
    FOREIGN KEY (tenant_id, base_id) REFERENCES system.settings_versions (tenant_id, id),
    FOREIGN KEY (tenant_id, version_id) REFERENCES system.settings_versions (tenant_id, id),
    CHECK (version_id IS NULL OR closed_at IS NOT NULL)
);
CREATE UNIQUE INDEX settings_batches_open_idx
    ON system.settings_batches (environment_id) WHERE closed_at IS NULL;
SELECT system.protect_table('system.settings_batches');
SELECT system.track_table('system.settings_batches');

-- How many changes it brings. NULL for the first one, and for those from before.
ALTER TABLE system.settings_versions ADD changes int;
