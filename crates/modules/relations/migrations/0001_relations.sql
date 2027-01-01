-- The types of relation between two objects, each in a module. Adding one changes nothing in
-- the structure of the database: two tables do for all of them.
CREATE TABLE relations.types (
    id           uuid PRIMARY KEY,
    -- Key of the module. The program checks it: another block has them.
    module       text NOT NULL,
    -- Never changes.
    key          text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- What the source is to the target, then the other way around, each one in several
    -- languages: {"fr": "A été apporté par"} and {"fr": "A apporté"}.
    labels       jsonb NOT NULL,
    inverse      jsonb NOT NULL,
    -- Types of the records, maybe the same.
    source       text NOT NULL,
    target       text NOT NULL,
    -- How many sources a target can have, and how many targets a source can have.
    sources      text NOT NULL CHECK (sources IN ('one', 'many')),
    targets      text NOT NULL CHECK (targets IN ('one', 'many')),
    -- Type of the record that tells more of each relation.
    middle       text,
    -- Keys of the guards: which sources can have one, which ones it is offered to, and which
    -- targets they can have.
    guard        text,
    offer_guard  text,
    search_guard text,
    -- Nobody adds any relation of this type since then.
    archived_at  timestamptz,
    UNIQUE (module, key)
);
SELECT kernel.track_table('relations.types');
-- They change in the production too, at once.
SELECT kernel.guard_live_settings('relations.types');

CREATE TABLE relations.relations (
    id            uuid PRIMARY KEY,
    -- A version can give a type again under another id: see `restructure`.
    type_id       uuid NOT NULL REFERENCES relations.types (id) ON DELETE CASCADE
                      DEFERRABLE INITIALLY DEFERRED,
    -- The records: their types, and their ids. No key can lead to any type.
    source_object text NOT NULL,
    source_id     uuid NOT NULL,
    target_object text NOT NULL,
    target_id     uuid NOT NULL,
    middle_object text,
    middle_id     uuid,
    -- As the type says: for the database to keep to it, whoever adds some at the same time.
    one_source    boolean NOT NULL,
    one_target    boolean NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT relations_self_check CHECK (source_id <> target_id),
    CHECK ((middle_object IS NULL) = (middle_id IS NULL))
);
CREATE UNIQUE INDEX relations_one_target_idx ON relations.relations (type_id, source_id)
    WHERE one_target;
CREATE UNIQUE INDEX relations_one_source_idx ON relations.relations (type_id, target_id)
    WHERE one_source;
-- Two records are only related once with a type, whichever way.
CREATE UNIQUE INDEX relations_pair_idx
    ON relations.relations (type_id, LEAST(source_id, target_id), GREATEST(source_id, target_id));
CREATE INDEX ON relations.relations (source_id);
CREATE INDEX ON relations.relations (target_id);
SELECT kernel.track_table('relations.relations', 'source_id');
CREATE INDEX ON relations.relations_history ((data ->> 'target_id'));
CREATE INDEX ON relations.relations_history ((data ->> 'type_id'));
SELECT kernel.guard_records('relations.relations');

CREATE FUNCTION relations.follow_type() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    UPDATE relations.relations
    SET one_source = NEW.sources = 'one', one_target = NEW.targets = 'one'
    WHERE type_id = NEW.id
        AND (one_source, one_target) IS DISTINCT FROM (NEW.sources = 'one', NEW.targets = 'one');
    RETURN NULL;
END
$$;
CREATE TRIGGER follow_type AFTER INSERT OR UPDATE ON relations.types
    FOR EACH ROW EXECUTE FUNCTION relations.follow_type();

CREATE FUNCTION relations.new_key(of_module text, name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'relation');
    found text;
    n int := 1;
BEGIN
    IF base !~ '^[a-z]' THEN
        base := 'r_' || base;
    END IF;
    found := base;
    WHILE EXISTS (SELECT FROM relations.types t WHERE t.module = of_module AND t.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;
