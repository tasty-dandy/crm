-- The tables that the modules of the tenant link to an object: one of theirs, or
-- one of a module of the program that they need. Their rows are in a table of
-- their own, in the schema of the module, made with it by the program: nothing
-- of the object changes.
CREATE TABLE schemas.linked_tables (
    id     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- The one that has it.
    module text NOT NULL REFERENCES schemas.modules (key) DEFERRABLE,
    -- Name of the object in the schemas: « accounts », or « m_sales.deal ».
    object text NOT NULL,
    -- Never changes. Among all that the object has, whichever modules tell it.
    key    text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- In each language: {"fr": "Lignes"}.
    labels jsonb NOT NULL,
    UNIQUE (object, key)
);
SELECT kernel.track_table('schemas.linked_tables');
SELECT kernel.guard_settings('schemas.linked_tables');

-- What a record brought by a module has in the tables linked to its object: by
-- key of the table, rows that bear the same id everywhere and for good.
-- {"lines": [{"id": "…", "extended": {"quantity": 12}}]}
ALTER TABLE schemas.reference ADD COLUMN linked jsonb NOT NULL DEFAULT '{}';
