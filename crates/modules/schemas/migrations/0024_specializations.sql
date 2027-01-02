-- A table with one row at most for each record: what only some of them have, on top of the
-- properties of their object. « lines » is a table with any number of rows.
ALTER TABLE schemas.linked_tables
    ADD COLUMN kind text NOT NULL DEFAULT 'lines'
        CHECK (kind IN ('lines', 'specialization')),
    -- Key of the guard that tells which records have it: all of them without one. No foreign
    -- key tells it, as the guards are in a module above this one.
    ADD COLUMN guard text,
    ADD CONSTRAINT linked_tables_guard_check
        CHECK (kind = 'specialization' OR guard IS NULL);
