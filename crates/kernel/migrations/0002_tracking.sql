-- Every change to a business table leaves a trace written by the database
-- itself:
--   kernel.events      why: the business fact
--   kernel.tracking    what: which table, which row, which action
--   <table>_history    content: the row after the change
-- The three share the id of the operation (one transaction).

CREATE FUNCTION kernel.current_operation() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.operation_id', true), '')::uuid $$;

CREATE FUNCTION kernel.current_actor() RETURNS text
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.actor', true), '') $$;

-- Lets a migration change the data of a tenant: its rows become visible and
-- the changes are attributed to "migration".
CREATE FUNCTION kernel.migrate_as_tenant(tenant uuid) RETURNS void
LANGUAGE sql
AS $$
    SELECT set_config('app.tenant_id', tenant::text, true),
           set_config('app.operation_id', gen_random_uuid()::text, true),
           set_config('app.actor', 'migration', true);
$$;

ALTER TABLE kernel.events ADD COLUMN operation_id uuid NOT NULL DEFAULT gen_random_uuid();
ALTER TABLE kernel.events ALTER COLUMN operation_id SET DEFAULT kernel.current_operation();
-- Only filled for events older than the history tables.
ALTER TABLE kernel.events ALTER COLUMN payload DROP NOT NULL;

CREATE TABLE kernel.tracking (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id    uuid NOT NULL REFERENCES kernel.tenants (id),
    operation_id uuid NOT NULL,
    occurred_at  timestamptz NOT NULL DEFAULT now(),
    actor        text NOT NULL,
    table_name   text NOT NULL,
    row_id       uuid NOT NULL,
    -- "snapshot": state of the row when its table started being tracked.
    action       text NOT NULL CHECK (action IN ('snapshot', 'insert', 'update', 'delete'))
);
CREATE INDEX tracking_operation_idx ON kernel.tracking (tenant_id, operation_id);
CREATE INDEX tracking_row_idx ON kernel.tracking (tenant_id, table_name, row_id, id);
SELECT kernel.protect_table('kernel.tracking');

CREATE FUNCTION kernel.write_history(source text, action text, data jsonb) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    tracking_id bigint;
BEGIN
    INSERT INTO kernel.tracking (tenant_id, operation_id, actor, table_name, row_id, action)
    VALUES ((data ->> 'tenant_id')::uuid, kernel.current_operation(), kernel.current_actor(),
            source, (data ->> 'id')::uuid, action)
    RETURNING id INTO tracking_id;
    EXECUTE format(
        'INSERT INTO %s (tracking_id, tenant_id, row_id, data) VALUES ($1, $2, $3, $4)',
        (source || '_history')::regclass
    ) USING tracking_id, (data ->> 'tenant_id')::uuid, (data ->> 'id')::uuid, data;
END
$$;

CREATE FUNCTION kernel.track_change() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    -- An update that changes nothing is not a change.
    IF TG_OP = 'UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN
        RETURN NULL;
    END IF;
    PERFORM kernel.write_history(
        TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME,
        lower(TG_OP),
        to_jsonb(CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END)
    );
    RETURN NULL;
END
$$;

CREATE FUNCTION kernel.refuse_change() RETURNS trigger
LANGUAGE plpgsql
AS $$ BEGIN RAISE EXCEPTION '% is append-only', TG_TABLE_NAME; END $$;

CREATE FUNCTION kernel.make_append_only(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TRIGGER append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION kernel.refuse_change()', target);
END
$$;
SELECT kernel.make_append_only('kernel.events');
SELECT kernel.make_append_only('kernel.tracking');

-- Every module calls this for each of its tables, which need the columns
-- "id uuid" and "tenant_id uuid". Creates <table>_history, and saves the rows
-- that already exist. `parent_column` is the column pointing to the owning
-- record, if any: it makes finding all past rows of that record fast.
CREATE FUNCTION kernel.track_table(target regclass, parent_column text DEFAULT NULL) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    source text;
    table_name text;
    tenant uuid;
BEGIN
    SELECT n.nspname || '.' || c.relname, c.relname INTO source, table_name
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    IF source !~ '^[a-z_]+\.[a-z][a-z0-9_]*$' OR length(table_name) > 40 THEN
        RAISE EXCEPTION 'cannot track %: use a short lowercase name', source;
    END IF;

    EXECUTE format(
        'CREATE TABLE %s_history (
            tracking_id bigint PRIMARY KEY REFERENCES kernel.tracking (id),
            tenant_id   uuid NOT NULL,
            row_id      uuid NOT NULL,
            data        jsonb NOT NULL
        )', source);
    EXECUTE format('CREATE INDEX ON %s_history (tenant_id, row_id, tracking_id)', source);
    IF parent_column IS NOT NULL THEN
        EXECUTE format('CREATE INDEX ON %s_history (tenant_id, (data ->> %L))',
                       source, parent_column);
    END IF;
    PERFORM kernel.protect_table((source || '_history')::regclass);
    PERFORM kernel.make_append_only((source || '_history')::regclass);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.track_change()', source);
    -- TRUNCATE would skip the trigger above.
    EXECUTE format(
        'CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION kernel.refuse_change()', source);

    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        EXECUTE format('SELECT kernel.write_history(%L, ''snapshot'', to_jsonb(t)) FROM %s t',
                       source, source);
    END LOOP;
END
$$;

-- Rows changed by some operations, with their content before and after.
CREATE FUNCTION kernel.changes(operations uuid[])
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
        RETURN QUERY EXECUTE format(
            'SELECT t.id, t.operation_id, t.table_name, t.row_id, t.action,
                    (SELECT p.data - ''tenant_id'' FROM %1$s p
                     WHERE p.row_id = h.row_id AND p.tracking_id < h.tracking_id
                     ORDER BY p.tracking_id DESC LIMIT 1),
                    CASE WHEN t.action <> ''delete'' THEN h.data - ''tenant_id'' END
             FROM kernel.tracking t JOIN %1$s h ON h.tracking_id = t.id
             WHERE t.operation_id = ANY ($1) AND t.table_name = $2',
            (source || '_history')::regclass
        ) USING operations, source;
    END LOOP;
END
$$;
