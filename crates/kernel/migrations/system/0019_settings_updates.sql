-- Each time that a tenant got the version of the settings tried in a copy.
CREATE TABLE system.settings_updates (
    id           uuid PRIMARY KEY,
    tenant_id    uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The copy and its name then: it may be gone since.
    source_id    uuid NOT NULL,
    source       text NOT NULL,
    from_id      uuid NOT NULL,
    version_id   uuid NOT NULL,
    -- Settings that records had, and that nobody wanted to keep.
    erased       uuid[] NOT NULL,
    started_by   text NOT NULL DEFAULT system.current_actor(),
    started_at   timestamptz NOT NULL DEFAULT now(),
    backed_up_at timestamptz,
    ended_at     timestamptz,
    -- Then nothing changed. The details are in the logs only.
    failure      text CHECK (failure IN
                     ('unreachable', 'busy', 'backup', 'used', 'stopped', 'unexpected')),
    FOREIGN KEY (tenant_id, from_id) REFERENCES system.settings_versions (tenant_id, id),
    FOREIGN KEY (tenant_id, version_id) REFERENCES system.settings_versions (tenant_id, id),
    CHECK (failure IS NULL OR ended_at IS NOT NULL)
);
SELECT system.protect_table('system.settings_updates');
SELECT system.track_table('system.settings_updates');

-- Those that are not over, for whoever finishes them: one at a time for each
-- tenant.
CREATE TABLE system.running_updates (
    update_id uuid PRIMARY KEY REFERENCES system.settings_updates (id) ON DELETE CASCADE,
    tenant_id uuid NOT NULL UNIQUE REFERENCES system.tenants (id) ON DELETE CASCADE,
    step      text NOT NULL DEFAULT 'waiting' CHECK (step IN ('waiting', 'backup', 'apply'))
);
