-- Every backup of a database, so that what was saved is known even where its files are not.
-- A row stays once its files are gone: it tells what came from what.
CREATE TABLE system.backups (
    -- That of the update that it was made for, if it was made for one.
    id         uuid PRIMARY KEY,
    -- NULL for the system database.
    tenant_id  uuid REFERENCES system.tenants (id),
    -- Otherwise made before an update.
    nightly    boolean NOT NULL,
    made_at    timestamptz NOT NULL DEFAULT now(),
    -- The version of the settings that it holds.
    version_id uuid REFERENCES system.settings_versions (id),
    -- The last event that it holds for sure.
    last_event uuid,
    -- NULL for those made before this was kept.
    bytes      bigint,
    -- The second place that has it. See system.backup_storage.
    sent_to    uuid,
    -- Nobody can go back to it any more.
    expired_at timestamptz,
    -- Its files are gone from everywhere.
    removed_at timestamptz,
    CHECK (nightly OR tenant_id IS NOT NULL),
    CHECK (removed_at IS NULL OR expired_at IS NOT NULL)
);
CREATE INDEX backups_tenant_idx ON system.backups (tenant_id, made_at);

-- The owner of the tables is held by their policies too, except here.
ALTER TABLE system.settings_updates NO FORCE ROW LEVEL SECURITY;
INSERT INTO system.backups (id, tenant_id, nightly, made_at, version_id, last_event)
SELECT id, tenant_id, false, backed_up_at, from_id, last_event
FROM system.settings_updates WHERE backed_up_at IS NOT NULL AND NOT in_copy;
ALTER TABLE system.settings_updates FORCE ROW LEVEL SECURITY;

-- Going back to any backup, not only to that of an update.
ALTER TABLE system.settings_updates
    DROP CONSTRAINT settings_updates_restored_id_fkey,
    ADD FOREIGN KEY (restored_id) REFERENCES system.backups (id),
    DROP COLUMN backed_up_at,
    DROP COLUMN last_event,
    -- A backup of the night may hold settings that no version has.
    ALTER COLUMN from_id DROP NOT NULL,
    ALTER COLUMN version_id DROP NOT NULL,
    ADD CHECK (restored_id IS NOT NULL OR (from_id IS NOT NULL AND version_id IS NOT NULL));

CREATE TABLE system.backup_settings (
    single   boolean PRIMARY KEY DEFAULT true CHECK (single),
    -- What tells this CRM from another one, where backups are sent.
    crm_id   uuid NOT NULL DEFAULT gen_random_uuid(),
    hour     smallint NOT NULL DEFAULT 2 CHECK (hour BETWEEN 0 AND 23),
    timezone text NOT NULL DEFAULT 'Europe/Paris',
    -- How long those of the night are kept.
    days     smallint NOT NULL DEFAULT 30 CHECK (days BETWEEN 1 AND 365)
);
INSERT INTO system.backup_settings DEFAULT VALUES;

-- Where backups are sent, away from the machine of the CRM. No row while there is none.
CREATE TABLE system.backup_storage (
    single   boolean PRIMARY KEY DEFAULT true CHECK (single),
    -- What the encrypted secret is bound to.
    id       uuid NOT NULL,
    -- Another one once the address or the bucket is another.
    place_id uuid NOT NULL,
    address  text NOT NULL,
    bucket   text NOT NULL,
    region   text NOT NULL,
    key_id   text NOT NULL,
    secret   bytea NOT NULL,
    -- Of the last call, if it failed. See the type ServiceFailure of the kernel.
    failure  jsonb
);

-- The databases that could not be saved the last time. The details are in the logs only.
CREATE TABLE system.backup_failures (
    -- NULL for the system database.
    tenant_id uuid REFERENCES system.tenants (id) ON DELETE CASCADE,
    failure   text NOT NULL CHECK (failure IN ('unreachable', 'unexpected')),
    tried_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE NULLS NOT DISTINCT (tenant_id)
);

-- The backup of this database reads the rows of all the tenants. It says so, as others say
-- which tenant they work for.
CREATE OR REPLACE FUNCTION system.protect_table(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', target);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', target);
    EXECUTE format(
        'CREATE POLICY tenant_isolation ON %s
            USING (tenant_id = system.current_tenant())
            WITH CHECK (tenant_id = system.current_tenant())',
        target
    );
    EXECUTE format(
        'CREATE POLICY whole_backup ON %s FOR SELECT
            USING (current_setting(''app.whole_backup'', true) = ''on'')',
        target
    );
END
$$;
DO $$
DECLARE
    target regclass;
BEGIN
    FOR target IN SELECT polrelid::regclass FROM pg_policy WHERE polname = 'tenant_isolation'
    LOOP
        EXECUTE format(
            'CREATE POLICY whole_backup ON %s FOR SELECT
                USING (current_setting(''app.whole_backup'', true) = ''on'')',
            target
        );
    END LOOP;
END
$$;
