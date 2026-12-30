-- A guard names some conditions on a type of record. Settings only: it never
-- names a person nor a record, and is the same in all the environments.
CREATE TABLE guards.guards (
    id         uuid PRIMARY KEY,
    -- What the modules use it by. Made when it is added, and never changed.
    key        text NOT NULL UNIQUE CHECK (key ~ '^[a-z0-9_]+$'),
    -- Type of record that it is about, e.g. "account".
    object     text NOT NULL,
    -- Type of the other record that it compares with, if it does.
    other      text,
    -- One version per language: {"fr": "Client en activité"}.
    labels     jsonb NOT NULL,
    -- A tree: groups and conditions. See the type Group of the program.
    definition jsonb NOT NULL
);
SELECT kernel.track_table('guards.guards');
-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('guards.guards');

-- A text as schemas.plain_label gives it, but with its capital letters.
CREATE FUNCTION guards.cased_text(value text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT regexp_replace(
        regexp_replace(normalize(btrim(value), NFD), '[\u0300-\u036f]', '', 'g'),
        '\s+', ' ', 'g')
$$;

CREATE FUNCTION guards.new_key(name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'guard');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM guards.guards g WHERE g.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;
