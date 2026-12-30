-- The objects that the tenant makes in its modules. The records of each one are
-- in a table of their own, m_<module>.<key>, made with it by the program.
CREATE TABLE schemas.objects (
    id      uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    module  text NOT NULL REFERENCES schemas.modules (key) DEFERRABLE,
    -- Never changes. The program refuses those that the other names of the
    -- schema could take.
    key     text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- One of them, then several, in each language: {"fr": "Opportunité"}.
    labels  jsonb NOT NULL,
    plurals jsonb NOT NULL,
    UNIQUE (module, key)
);
SELECT kernel.track_table('schemas.objects');
SELECT kernel.guard_settings('schemas.objects');

-- The module of the tenant that a list was made in. NULL for those made on the
-- objects of the program: any module that needs this one can use them.
ALTER TABLE schemas.lists
    ADD COLUMN own_module text REFERENCES schemas.modules (key) DEFERRABLE,
    ADD CONSTRAINT lists_own_module_check CHECK (module IS NULL OR own_module IS NULL);
