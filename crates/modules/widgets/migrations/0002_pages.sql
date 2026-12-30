-- The pages that a tenant makes in its modules. Each one starts from no record.
-- What is on it is a layout like the others: its screen is m_<module>:page:<key>.
CREATE TABLE widgets.pages (
    id      uuid PRIMARY KEY,
    -- Key of the module. The program checks it: another block has them.
    module  text NOT NULL,
    -- Never changes.
    key     text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- One version per language: {"fr": "Suivi commercial"}.
    labels  jsonb NOT NULL,
    in_menu boolean NOT NULL,
    -- What it comes after in the menu: a type of record, or the screen of another
    -- page. NULL: after all of them.
    follows text,
    UNIQUE (module, key)
);
SELECT kernel.track_table('widgets.pages');
SELECT kernel.guard_settings('widgets.pages');
