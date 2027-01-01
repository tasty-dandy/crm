-- What makes a record the duplicate of another one: these fields are the same in both.
CREATE TABLE schemas.duplicate_rules (
    id     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Name in the schemas of the table that has the fields: « accounts »,
    -- « accounts.addresses » or « m_sales.deal ». The rule is in its module.
    target text NOT NULL,
    -- Never changes.
    key    text NOT NULL CHECK (key ~ '^[a-z0-9_]{1,63}$'),
    labels jsonb NOT NULL,
    -- « registration_number » for what the table has of its own, « extended.size » for a
    -- property. All of them have to be the same, and filled in.
    fields text[] NOT NULL CHECK (cardinality(fields) > 0),
    -- Texts are the same whatever their capitals, their accents and their spaces.
    loose  boolean NOT NULL DEFAULT true,
    UNIQUE (target, key)
);
SELECT kernel.track_table('schemas.duplicate_rules');
SELECT kernel.guard_settings('schemas.duplicate_rules');

-- What each rule looks at in each row, kept by the triggers that schemas.compare_rows
-- makes. Neither a setting nor something that people know: it can be made again.
CREATE TABLE schemas.compared (
    rule   uuid NOT NULL,
    record uuid NOT NULL,
    -- The record that the row belongs to, or itself.
    owner  uuid NOT NULL,
    -- Never the values: they can be long, and say something of someone.
    hash   bytea NOT NULL,
    -- The owner is not archived.
    active boolean NOT NULL,
    PRIMARY KEY (rule, record),
    -- At the end of the transaction: two records can exchange their values. Whoever comes
    -- second waits for the first one.
    CONSTRAINT compared_once EXCLUDE USING btree (rule WITH =, hash WITH =)
        WHERE (active) DEFERRABLE INITIALLY DEFERRED
);
CREATE INDEX ON schemas.compared (rule, hash);
CREATE INDEX ON schemas.compared (owner);
CREATE INDEX ON schemas.compared (record);

-- A value as it is compared. NULL for an empty one.
CREATE FUNCTION schemas.comparable(value jsonb, loose boolean) RETURNS text
LANGUAGE sql STABLE
AS $$
    SELECT NULLIF(CASE jsonb_typeof(value)
        WHEN 'number' THEN trim_scale((value #>> '{}')::numeric)::text
        WHEN 'string' THEN CASE
            WHEN loose THEN regexp_replace(schemas.plain_label(value #>> '{}'),
                                           '[\s\u00a0\u2009\u202f]+', '', 'g')
            WHEN btrim(value #>> '{}') = '' THEN ''
            ELSE value #>> '{}'
        END
        ELSE value #>> '{}'
    END, '')
$$;

-- All that a rule looks at in a row. NULL if something is missing.
CREATE FUNCTION schemas.compared_hash(row_data jsonb, loose boolean, columns text[])
RETURNS bytea
LANGUAGE sql STABLE
AS $$
    SELECT CASE WHEN bool_and(value IS NOT NULL)
        THEN sha256(convert_to(jsonb_agg(value ORDER BY rank)::text, 'UTF8')) END
    FROM (SELECT rank, schemas.comparable(row_data -> name, loose) AS value
          FROM unnest(columns) WITH ORDINALITY c (name, rank)) v
$$;

-- Whoever writes the same values at the same time waits for the end of this transaction, and
-- then sees what it did. A few locks at most, however many rows are written.
CREATE FUNCTION schemas.wait_for_same(rule uuid, hash bytea) RETURNS void
LANGUAGE sql
AS $$
    SELECT pg_advisory_xact_lock(hashtext('schemas.compared:' || rule),
                                 get_byte(hash, 0) * 4 + get_byte(hash, 1) / 64)
$$;

-- Arguments: the rule, whether it is loose, the table of the owner and the column that
-- leads to it, both empty for an object, then the columns compared.
CREATE FUNCTION schemas.compare() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    looked_at uuid := TG_ARGV[0];
    row_data jsonb;
    old_data jsonb;
    now_hash bytea;
    now_owner uuid;
    now_active boolean;
BEGIN
    IF TG_OP = 'DELETE' THEN
        DELETE FROM schemas.compared WHERE rule = looked_at AND record = OLD.id;
        RETURN NULL;
    END IF;
    row_data := to_jsonb(NEW);
    now_hash := schemas.compared_hash(row_data, TG_ARGV[1]::boolean, TG_ARGV[4:]);
    IF now_hash IS NULL THEN
        DELETE FROM schemas.compared WHERE rule = looked_at AND record = NEW.id;
        RETURN NULL;
    END IF;
    IF TG_ARGV[2] = '' THEN
        now_owner := NEW.id;
        now_active := row_data ->> 'archived_at' IS NULL;
    ELSE
        now_owner := row_data ->> TG_ARGV[3];
    END IF;
    -- Most changes are about something else.
    IF TG_OP = 'UPDATE' THEN
        old_data := to_jsonb(OLD);
        IF now_hash = schemas.compared_hash(old_data, TG_ARGV[1]::boolean, TG_ARGV[4:])
            AND (TG_ARGV[2] = '' OR old_data -> TG_ARGV[3] = row_data -> TG_ARGV[3])
            AND (TG_ARGV[2] <> ''
                 OR (old_data ->> 'archived_at' IS NULL) = (row_data ->> 'archived_at' IS NULL))
        THEN
            RETURN NULL;
        END IF;
    END IF;
    IF TG_ARGV[2] <> '' THEN
        -- Nobody archives it nor restores it meanwhile.
        EXECUTE format('SELECT archived_at IS NULL FROM %s WHERE id = $1 FOR SHARE', TG_ARGV[2])
            INTO now_active USING now_owner;
        now_active := COALESCE(now_active, false);
    END IF;
    -- What is made up for a copy can be the same by chance: this stops nobody.
    IF now_active AND current_setting('app.made_up', true) = 'on' THEN
        now_active := NOT EXISTS (
            SELECT FROM schemas.compared
            WHERE rule = looked_at AND hash = now_hash AND active AND record <> NEW.id);
    ELSIF now_active THEN
        PERFORM schemas.wait_for_same(looked_at, now_hash);
    END IF;
    INSERT INTO schemas.compared AS c (rule, record, owner, hash, active)
    VALUES (looked_at, NEW.id, now_owner, now_hash, now_active)
    ON CONFLICT (rule, record) DO UPDATE
        SET owner = excluded.owner, hash = excluded.hash, active = excluded.active
        WHERE (c.owner, c.hash, c.active)
            IS DISTINCT FROM (excluded.owner, excluded.hash, excluded.active);
    RETURN NULL;
END
$$;

-- The rows of a linked table follow their record. Argument: the rule.
CREATE FUNCTION schemas.compare_owned() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.archived_at IS NULL THEN
        PERFORM schemas.wait_for_same(rule, hash) FROM
            (SELECT rule, hash FROM schemas.compared
             WHERE rule = TG_ARGV[0]::uuid AND owner = NEW.id ORDER BY hash) c;
    END IF;
    UPDATE schemas.compared SET active = NEW.archived_at IS NULL
    WHERE rule = TG_ARGV[0]::uuid AND owner = NEW.id;
    RETURN NULL;
END
$$;

-- The rule starts to look at these rows. `owner_table` and `owner_column` are empty for an
-- object. The files of the versions of the settings call these two: they must go on working.
CREATE FUNCTION schemas.compare_rows(rule uuid, rows regclass, owner_table text,
    owner_column text, loose boolean, VARIADIC columns text[]) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    name text := 'compare_' || replace(rule::text, '-', '');
    arguments text;
BEGIN
    SELECT string_agg(quote_literal(argument), ', ' ORDER BY rank) INTO arguments
    FROM unnest(ARRAY[rule::text, loose::text, owner_table, owner_column] || columns)
        WITH ORDINALITY a (argument, rank);
    EXECUTE format(
        'CREATE TRIGGER %I AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION schemas.compare(%s)', name, rows, arguments);
    IF owner_table = '' THEN
        EXECUTE format(
            'INSERT INTO schemas.compared (rule, record, owner, hash, active)
             SELECT $1, id, id, hash, archived_at IS NULL
             FROM (SELECT r.id, r.archived_at,
                       schemas.compared_hash(to_jsonb(r), $2, $3) AS hash FROM %s r) r
             WHERE hash IS NOT NULL', rows) USING rule, loose, columns;
    ELSE
        EXECUTE format(
            'CREATE TRIGGER %I AFTER UPDATE OF archived_at ON %s FOR EACH ROW
                WHEN ((OLD.archived_at IS NULL) IS DISTINCT FROM (NEW.archived_at IS NULL))
                EXECUTE FUNCTION schemas.compare_owned(%L)', name, owner_table, rule);
        EXECUTE format(
            'INSERT INTO schemas.compared (rule, record, owner, hash, active)
             SELECT $1, r.id, o.id, hash, o.archived_at IS NULL
             FROM (SELECT r.id, r.%I AS owner,
                       schemas.compared_hash(to_jsonb(r), $2, $3) AS hash FROM %s r) r
             JOIN %s o ON o.id = r.owner
             WHERE hash IS NOT NULL', owner_column, rows, owner_table)
            USING rule, loose, columns;
    END IF;
END
$$;

-- The rule no longer looks at anything.
CREATE FUNCTION schemas.stop_comparing(gone uuid) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    made record;
BEGIN
    FOR made IN
        SELECT tgname, tgrelid::regclass AS of_table FROM pg_trigger
        WHERE tgname = 'compare_' || replace(gone::text, '-', '')
    LOOP
        EXECUTE format('DROP TRIGGER %I ON %s', made.tgname, made.of_table);
    END LOOP;
    DELETE FROM schemas.compared WHERE rule = gone;
END
$$;
