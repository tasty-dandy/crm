-- The records that a module of the tenant brings with it. They are settings:
-- typed with the module, they follow it wherever it goes. The record itself is
-- in the table of its object.
CREATE TABLE schemas.reference (
    id        uuid PRIMARY KEY,
    object_id uuid NOT NULL REFERENCES schemas.objects (id) DEFERRABLE,
    -- The same everywhere and for good: that is how the record is known from one
    -- version to the next, whatever its name.
    record_id uuid NOT NULL UNIQUE,
    name      text NOT NULL,
    -- By key of the fields, as people see them. Never anyone in charge.
    extended  jsonb NOT NULL DEFAULT '{}'
);
CREATE INDEX ON schemas.reference (object_id);
SELECT kernel.track_table('schemas.reference');
SELECT kernel.guard_settings('schemas.reference');
