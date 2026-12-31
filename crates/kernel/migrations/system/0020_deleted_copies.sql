-- A copy can be deleted: nobody enters it from then on, and it goes away once
-- its database is dropped.
ALTER TABLE system.tenants
    DROP CONSTRAINT tenants_state_check,
    ADD CONSTRAINT tenants_state_check CHECK (state IN ('creating', 'open', 'deleting'));

-- What remembers a copy stays when it is gone: the copies made from it, and the
-- changes that were tried there.
ALTER TABLE system.tenants DROP CONSTRAINT tenants_source_id_fkey;
ALTER TABLE system.settings_batches DROP CONSTRAINT settings_batches_environment_id_fkey;
