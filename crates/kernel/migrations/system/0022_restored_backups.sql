-- A production can go back to the backup made before one of its updates. That
-- is an update too: it has its own backup, and gives the version of then. No
-- copy is concerned.
ALTER TABLE system.settings_updates
    ALTER source_id DROP NOT NULL,
    ALTER source DROP NOT NULL,
    -- The update whose backup is put back.
    ADD restored_id uuid REFERENCES system.settings_updates (id),
    -- The last event that its own backup holds.
    ADD last_event uuid,
    ADD CHECK ((restored_id IS NULL) = (source_id IS NOT NULL)),
    ADD CHECK ((source IS NULL) = (source_id IS NULL)),
    ADD CHECK (restored_id IS NULL OR NOT in_copy);

-- Databases of tenants that nobody enters: the one that a backup is being put
-- back in, and the one that it took the place of. They are dropped as soon as
-- the update of the tenant is over.
CREATE TABLE system.spare_databases (
    server_id     uuid NOT NULL REFERENCES system.servers (id),
    database_name text NOT NULL,
    tenant_id     uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    PRIMARY KEY (server_id, database_name)
);
