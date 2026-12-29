-- What a record has several of, or a group of values, is in tables of its own:
-- its inner tables. Each row there has a "parent_id", the record or the row of
-- another inner table, and goes away with it. The record is still told as a
-- whole: its history has what is there with its own columns, as given by the
-- function <table>_inner, which whoever adds or removes an inner table replaces.

-- Writes a state of a record in its history, unless it is there already.
CREATE FUNCTION kernel.track_state(source text, id uuid, action text, data jsonb) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    known jsonb;
    tracking_id bigint;
BEGIN
    IF action = 'update' THEN
        EXECUTE format('SELECT h.data FROM %s h WHERE h.row_id = $1
                        ORDER BY h.tracking_id DESC LIMIT 1', (source || '_history')::regclass)
            INTO known USING id;
        IF known = data THEN
            RETURN;
        END IF;
    END IF;
    INSERT INTO kernel.tracking (operation_id, actor, table_name, row_id, action)
    VALUES (kernel.current_operation(), kernel.current_actor(), source, id, action)
    RETURNING tracking.id INTO tracking_id;
    EXECUTE format('INSERT INTO %s (tracking_id, row_id, data) VALUES ($1, $2, $3)',
                   (source || '_history')::regclass)
        USING tracking_id, id, data;
END
$$;

-- Instead of kernel.track_change, for a table that can have inner ones.
CREATE FUNCTION kernel.track_record() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    source text := TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME;
    data jsonb;
BEGIN
    IF TG_OP = 'UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN
        RETURN NULL;
    END IF;
    IF TG_OP = 'DELETE' THEN
        data := to_jsonb(OLD);
    ELSE
        EXECUTE format('SELECT $1 || %s_inner($2)', source)
            INTO data USING to_jsonb(NEW), NEW.id;
    END IF;
    PERFORM kernel.track_state(source, (data ->> 'id')::uuid, lower(TG_OP), data);
    RETURN NULL;
END
$$;

-- Its arguments: the table of the records, then the inner tables between this
-- one and that one, the closest first.
CREATE FUNCTION kernel.track_inner() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    source text := TG_ARGV[0];
    ids text := 'SELECT parent_id FROM changed';
    row_id uuid;
    data jsonb;
BEGIN
    IF TG_OP = 'UPDATE' THEN
        ids := ids || ' UNION SELECT parent_id FROM previous';
    END IF;
    FOR i IN 1 .. TG_NARGS - 1 LOOP
        ids := format('SELECT parent_id FROM %s WHERE id IN (%s)', TG_ARGV[i], ids);
    END LOOP;
    -- Those that are gone say it themselves.
    FOR row_id, data IN EXECUTE format(
        'SELECT t.id, to_jsonb(t) || %1$s_inner(t.id) FROM %1$s t WHERE t.id IN (%2$s)',
        source, ids)
    LOOP
        PERFORM kernel.track_state(source, row_id, 'update', data);
    END LOOP;
    RETURN NULL;
END
$$;

-- A module calls this once for a table of records, already tracked, that can
-- have inner ones.
CREATE FUNCTION kernel.allow_inner(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE FUNCTION %s_inner(uuid) RETURNS jsonb LANGUAGE sql STABLE
            AS ''SELECT ''''{}''''::jsonb''', target);
    EXECUTE format('DROP TRIGGER track_change ON %s', target);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.track_record()', target);
END
$$;

-- For each new inner table, instead of kernel.track_table and
-- kernel.guard_records. `owners` are the arguments of kernel.track_inner. The
-- files of the versions of the settings call it: it must go on working.
CREATE FUNCTION kernel.add_inner(target regclass, VARIADIC owners text[]) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    arguments text;
    event record;
BEGIN
    SELECT string_agg(quote_literal(owner), ', ' ORDER BY rank) INTO arguments
    FROM unnest(owners) WITH ORDINALITY o (owner, rank);
    FOR event IN
        SELECT * FROM (VALUES
            ('track_change', 'INSERT', 'NEW TABLE AS changed'),
            ('track_update', 'UPDATE', 'OLD TABLE AS previous NEW TABLE AS changed'),
            ('track_delete', 'DELETE', 'OLD TABLE AS changed')) e (name, action, rows)
    LOOP
        EXECUTE format(
            'CREATE TRIGGER %I AFTER %s ON %s REFERENCING %s
                FOR EACH STATEMENT EXECUTE FUNCTION kernel.track_inner(%s)',
            event.name, event.action, target, event.rows, arguments);
    END LOOP;
    EXECUTE format(
        'CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION kernel.refuse_change()', target);
    PERFORM kernel.guard_records(target);
END
$$;
