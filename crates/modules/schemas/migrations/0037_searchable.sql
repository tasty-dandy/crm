-- Whether what is typed in the search of the whole CRM is looked for in the values of a
-- field. Nothing is, until someone says so.
ALTER TABLE schemas.fields
    ADD COLUMN searchable boolean NOT NULL DEFAULT false
        CHECK (NOT searchable OR type IN ('text', 'number', 'date', 'list', 'link'));

-- The same for the fields that the CRM supplies.
CREATE TABLE schemas.searchable_fields (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Full name of the table: « accounts.accounts ».
    table_name text NOT NULL,
    key        text NOT NULL,
    UNIQUE (table_name, key)
);
SELECT kernel.track_table('schemas.searchable_fields');
SELECT kernel.guard_settings('schemas.searchable_fields');
