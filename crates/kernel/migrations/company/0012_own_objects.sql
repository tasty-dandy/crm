-- The objects that a tenant makes in its modules have a table each, in a schema
-- named after the module: it can have digits.
CREATE OR REPLACE FUNCTION kernel.track_table(target regclass, parent_column text DEFAULT NULL)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    source text;
    table_name text;
BEGIN
    SELECT n.nspname || '.' || c.relname, c.relname INTO source, table_name
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    IF source !~ '^[a-z_][a-z0-9_]*\.[a-z][a-z0-9_]*$' OR length(table_name) > 40 THEN
        RAISE EXCEPTION 'cannot track %: use a short lowercase name', source;
    END IF;

    EXECUTE format(
        'CREATE TABLE %s_history (
            tracking_id bigint PRIMARY KEY REFERENCES kernel.tracking (id),
            row_id      uuid NOT NULL,
            data        jsonb NOT NULL
        )', source);
    EXECUTE format('CREATE INDEX ON %s_history (row_id, tracking_id)', source);
    IF parent_column IS NOT NULL THEN
        EXECUTE format('CREATE INDEX ON %s_history ((data ->> %L))', source, parent_column);
    END IF;
    PERFORM kernel.make_append_only((source || '_history')::regclass);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.track_change()', source);
    -- TRUNCATE would skip the trigger above.
    EXECUTE format(
        'CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION kernel.refuse_change()', source);
END
$$;

-- The same as before, but for the tables that are gone with their history: the
-- journal still tells what happened to the others.
CREATE OR REPLACE FUNCTION kernel.changes(operations uuid[])
RETURNS TABLE (tracking_id bigint, operation_id uuid, table_name text, row_id uuid,
               action text, before jsonb, after jsonb)
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    source text;
BEGIN
    FOR source IN
        SELECT DISTINCT t.table_name FROM kernel.tracking t WHERE t.operation_id = ANY (operations)
    LOOP
        CONTINUE WHEN to_regclass(source || '_history') IS NULL;
        RETURN QUERY EXECUTE format(
            'SELECT t.id, t.operation_id, t.table_name, t.row_id, t.action,
                    (SELECT p.data FROM %1$s p
                     WHERE p.row_id = h.row_id AND p.tracking_id < h.tracking_id
                     ORDER BY p.tracking_id DESC LIMIT 1),
                    CASE WHEN t.action <> ''delete'' THEN h.data END
             FROM kernel.tracking t JOIN %1$s h ON h.tracking_id = t.id
             WHERE t.operation_id = ANY ($1) AND t.table_name = $2',
            (source || '_history')::regclass
        ) USING operations, source;
    END LOOP;
END
$$;

-- The same as before, for a table whose name is a word of SQL too.
CREATE OR REPLACE FUNCTION kernel.allow_inner(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    source text;
BEGIN
    SELECT n.nspname || '.' || c.relname INTO source
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    EXECUTE format(
        'CREATE FUNCTION %s_inner(uuid) RETURNS jsonb LANGUAGE sql STABLE
            AS ''SELECT ''''{}''''::jsonb''', source);
    EXECUTE format('DROP TRIGGER track_change ON %s', target);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.track_record()', target);
END
$$;
