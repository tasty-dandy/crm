-- What to show of a type of record, wherever it is put. Settings only: it never
-- names a person nor a record.
CREATE TABLE widgets.widgets (
    id         uuid PRIMARY KEY,
    -- What the layouts use it by. Made when it is added, and never changed.
    key        text NOT NULL UNIQUE CHECK (key ~ '^[a-z0-9_]+$'),
    -- One version per language: {"fr": "Contacts"}.
    labels     jsonb NOT NULL,
    -- Key of a component of the program.
    component  text NOT NULL,
    -- Type of record that it shows, e.g. "contact".
    object     text NOT NULL,
    -- See the type Definition of the program.
    definition jsonb NOT NULL
);
SELECT kernel.track_table('widgets.widgets');
SELECT kernel.guard_settings('widgets.widgets');

-- What is on a screen: a tree of sections. A screen that is not here is as it
-- comes.
CREATE TABLE widgets.layouts (
    id         uuid PRIMARY KEY,
    -- Key that a module gives to its screen.
    screen     text NOT NULL UNIQUE,
    -- See the type Section of the program.
    definition jsonb NOT NULL
);
SELECT kernel.track_table('widgets.layouts');
SELECT kernel.guard_settings('widgets.layouts');

CREATE FUNCTION widgets.new_key(name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'widget');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM widgets.widgets w WHERE w.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;
