CREATE TABLE schemas.schemas (
    id          uuid PRIMARY KEY,
    -- Type of record it extends, e.g. "accounts": one schema for each. NULL for
    -- a schema that only describes a structure nested in others.
    target      text UNIQUE,
    name        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);
SELECT kernel.track_table('schemas.schemas');

-- A field that a record uses is archived, never deleted: its values keep a
-- meaning.
CREATE TABLE schemas.fields (
    id               uuid PRIMARY KEY,
    schema_id        uuid NOT NULL REFERENCES schemas.schemas (id),
    key              text NOT NULL,
    -- Column of the table of the records that holds its values. Made from the
    -- key, never changed and never given to another field. NULL for a field of
    -- a nested structure, whose values are inside those of another one.
    column_name      text,
    -- One version per language: {"fr": "Effectif", "en": "Headcount"}.
    labels           jsonb NOT NULL,
    type             text NOT NULL
        CHECK (type IN ('text', 'number', 'boolean', 'date', 'choice', 'object')),
    multiple         boolean NOT NULL,
    required         boolean NOT NULL,
    -- A choice keeps the same value in the records, whatever its names:
    -- [{"value": "sme", "labels": {"fr": "PME", "en": "SME"}}].
    options          jsonb NOT NULL,
    nested_schema_id uuid REFERENCES schemas.schemas (id),
    position         int NOT NULL,
    archived_at      timestamptz,
    UNIQUE (schema_id, key),
    UNIQUE (schema_id, column_name),
    CHECK ((type = 'object') = (nested_schema_id IS NOT NULL)),
    CHECK ((type = 'choice') = (jsonb_array_length(options) > 0))
);
SELECT kernel.track_table('schemas.fields', 'schema_id');

-- Two labels that only differ by case, accents or spaces are the same name.
CREATE FUNCTION schemas.plain_label(label text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT regexp_replace(
        lower(regexp_replace(normalize(btrim(label), NFD), '[\u0300-\u036f]', '', 'g')),
        '\s+', ' ', 'g')
$$;

-- All the lists of values that a tenant makes its own: the types of addresses,
-- the industries... A module adds a list here instead of a table.
CREATE TABLE schemas.lists (
    id     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Starts with the name of its module, e.g. "accounts.address_types".
    key    text NOT NULL UNIQUE,
    module text NOT NULL,
    labels jsonb NOT NULL,
    -- Its values can be parts of others of the same list.
    tree   boolean NOT NULL DEFAULT false,
    CHECK (starts_with(key, module || '.'))
);
SELECT kernel.track_table('schemas.lists');

CREATE TABLE schemas.list_values (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    list        text NOT NULL REFERENCES schemas.lists (key),
    -- Made from the name when it is added. A new name does not change it.
    key         text NOT NULL,
    -- One version per language: {"fr": "Livraison", "en": "Shipping"}.
    labels      jsonb NOT NULL,
    -- Among those of the same parent.
    position    int NOT NULL,
    parent_id   uuid,
    archived_at timestamptz,
    UNIQUE (list, key),
    -- For those who hold a value by its id, and must not take it from another
    -- list. The parent first.
    UNIQUE (list, id),
    FOREIGN KEY (list, parent_id) REFERENCES schemas.list_values (list, id) DEFERRABLE
);
CREATE INDEX list_values_parent_idx ON schemas.list_values (parent_id);
SELECT kernel.track_table('schemas.list_values');

CREATE FUNCTION schemas.check_parent() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    is_tree boolean;
BEGIN
    -- One at a time: two changes could each be right, and make a loop together.
    SELECT tree INTO is_tree FROM schemas.lists WHERE key = NEW.list FOR NO KEY UPDATE;
    IF NOT is_tree THEN
        RAISE EXCEPTION 'the list % is not a tree', NEW.list USING ERRCODE = 'check_violation';
    END IF;
    IF EXISTS (
        WITH RECURSIVE above AS (
            SELECT parent_id FROM schemas.list_values WHERE id = NEW.id
            UNION
            SELECT v.parent_id FROM schemas.list_values v JOIN above a ON v.id = a.parent_id
        ) SELECT FROM above WHERE parent_id = NEW.id
    ) THEN
        RAISE EXCEPTION 'the value % is inside itself', NEW.id USING ERRCODE = 'check_violation';
    END IF;
    RETURN NULL;
END
$$;
CREATE CONSTRAINT TRIGGER check_parent AFTER INSERT OR UPDATE ON schemas.list_values
    DEFERRABLE FOR EACH ROW WHEN (NEW.parent_id IS NOT NULL)
    EXECUTE FUNCTION schemas.check_parent();

CREATE FUNCTION schemas.check_tree() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF EXISTS (SELECT FROM schemas.list_values WHERE list = NEW.key AND parent_id IS NOT NULL) THEN
        RAISE EXCEPTION 'the list % is a tree', NEW.key USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER check_tree BEFORE UPDATE ON schemas.lists
    FOR EACH ROW WHEN (OLD.tree AND NOT NEW.tree) EXECUTE FUNCTION schemas.check_tree();

-- A key that no value of the list has, made from a name.
CREATE FUNCTION schemas.new_key(of_list text, name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(NULLIF(btrim(regexp_replace(
        schemas.plain_label(name), '[^a-z0-9]+', '_', 'g'), '_'), ''), 'value');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM schemas.list_values v WHERE v.list = of_list AND v.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;
