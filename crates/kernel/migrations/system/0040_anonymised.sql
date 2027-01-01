-- The records of people that were anonymised, so that it is done again each time a backup
-- from before is put back. Neither their name nor anything else about them is here.
CREATE TABLE system.anonymised (
    tenant_id     uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    -- Type of the record, and its id.
    object        text NOT NULL,
    record_id     uuid NOT NULL,
    anonymised_at timestamptz NOT NULL,
    anonymised_by text NOT NULL,
    PRIMARY KEY (tenant_id, object, record_id)
);
SELECT system.protect_table('system.anonymised');
