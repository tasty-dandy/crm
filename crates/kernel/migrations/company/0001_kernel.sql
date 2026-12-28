-- What the kernel puts in the database of each tenant. Everything here belongs
-- to a single one: the separation is the database itself.

CREATE FUNCTION kernel.current_operation() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.operation_id', true), '')::uuid $$;

CREATE FUNCTION kernel.current_actor() RETURNS text
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.actor', true), '') $$;

-- The event being handled, if any.
CREATE FUNCTION kernel.current_cause() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.cause_id', true), '')::uuid $$;

-- Every change to a business table leaves a trace written by the database
-- itself:
--   kernel.events      why: the business fact
--   kernel.tracking    what: which table, which row, which action
--   <table>_history    content: the row after the change
-- The three share the id of the operation (one transaction).
CREATE TABLE kernel.events (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- What tells an event from any other, for ever.
    uid          uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    operation_id uuid NOT NULL DEFAULT kernel.current_operation(),
    occurred_at  timestamptz NOT NULL DEFAULT now(),
    actor        text NOT NULL,
    kind         text NOT NULL,
    -- "contact.updated" is about a "contact".
    object_type  text NOT NULL GENERATED ALWAYS AS (split_part(kind, '.', 1)) STORED,
    -- Form of the data given with the event.
    version      int NOT NULL,
    entity_id    uuid NOT NULL,
    -- Other objects concerned: [{"type": "account", "id": "..."}].
    related      jsonb NOT NULL DEFAULT '[]',
    -- What was given with a reminder.
    payload      jsonb,
    -- Last change known when the event was recorded, 0 before the first one.
    -- The state of the object is read up to it in the history tables, and
    -- never copied here.
    tracking_id  bigint NOT NULL,
    -- The event whose handling led to this one, the first of all, the number of
    -- events between them, and who was at the origin.
    cause_id     uuid,
    root_id      uuid,
    depth        int NOT NULL DEFAULT 0,
    root_actor   text
);
CREATE INDEX events_entity_idx ON kernel.events (entity_id, id);
CREATE INDEX events_operation_idx ON kernel.events (operation_id);

CREATE TABLE kernel.tracking (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    operation_id uuid NOT NULL,
    occurred_at  timestamptz NOT NULL DEFAULT now(),
    actor        text NOT NULL,
    table_name   text NOT NULL,
    row_id       uuid NOT NULL,
    action       text NOT NULL CHECK (action IN ('insert', 'update', 'delete'))
);
CREATE INDEX tracking_operation_idx ON kernel.tracking (operation_id);
CREATE INDEX tracking_row_idx ON kernel.tracking (table_name, row_id, id);

CREATE FUNCTION kernel.track_change() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    source text := TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME;
    data jsonb;
    tracking_id bigint;
BEGIN
    -- An update that changes nothing is not a change.
    IF TG_OP = 'UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN
        RETURN NULL;
    END IF;
    data := to_jsonb(CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END);
    INSERT INTO kernel.tracking (operation_id, actor, table_name, row_id, action)
    VALUES (kernel.current_operation(), kernel.current_actor(), source,
            (data ->> 'id')::uuid, lower(TG_OP))
    RETURNING id INTO tracking_id;
    EXECUTE format('INSERT INTO %s (tracking_id, row_id, data) VALUES ($1, $2, $3)',
                   (source || '_history')::regclass)
        USING tracking_id, (data ->> 'id')::uuid, data;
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

-- Every module calls this for each of its tables, still empty, which need the
-- column "id uuid". Creates <table>_history. `parent_column` is the column
-- pointing to the owning record, if any: it makes finding all past rows of that
-- record fast.
CREATE FUNCTION kernel.track_table(target regclass, parent_column text DEFAULT NULL) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    source text;
    table_name text;
BEGIN
    SELECT n.nspname || '.' || c.relname, c.relname INTO source, table_name
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    IF source !~ '^[a-z_]+\.[a-z][a-z0-9_]*$' OR length(table_name) > 40 THEN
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

-- No change without an event: checked when the transaction ends, whatever the
-- way the rows were changed. Migrations put the first rows without one.
CREATE FUNCTION kernel.require_event() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM kernel.events e WHERE e.operation_id = NEW.operation_id) THEN
        RAISE EXCEPTION 'change of % without an event', NEW.table_name
            USING HINT = 'Call events::record in the same transaction.';
    END IF;
    RETURN NULL;
END
$$;
CREATE CONSTRAINT TRIGGER require_event AFTER INSERT ON kernel.tracking
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.actor <> 'migration')
    EXECUTE FUNCTION kernel.require_event();

-- What the modules of the program listen to, written when it opens the
-- database.
CREATE TABLE kernel.listeners (
    name   text PRIMARY KEY,
    kinds  text[] NOT NULL,
    active boolean NOT NULL DEFAULT true
);

-- Events still to be handled, by listener. A row goes away in the transaction
-- that handles it.
CREATE TABLE kernel.deliveries (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    listener        text NOT NULL,
    event_id        bigint NOT NULL REFERENCES kernel.events (id),
    object_id       uuid NOT NULL,
    attempts        int NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    -- Given up, until an administrator tries again.
    set_aside_at    timestamptz,
    error           jsonb,
    -- Handled even at the end of too long a chain: an administrator said so.
    approved        boolean NOT NULL DEFAULT false,
    UNIQUE (listener, event_id)
);
CREATE INDEX deliveries_object_idx ON kernel.deliveries (listener, object_id, event_id);
CREATE INDEX deliveries_due_idx
    ON kernel.deliveries (next_attempt_at) WHERE set_aside_at IS NULL;

CREATE FUNCTION kernel.deliver() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    INSERT INTO kernel.deliveries (listener, event_id, object_id)
    SELECT l.name, NEW.id, NEW.entity_id
    FROM kernel.listeners l WHERE l.active AND NEW.kind = ANY (l.kinds);
    RETURN NULL;
END
$$;
CREATE TRIGGER deliver AFTER INSERT ON kernel.events
    FOR EACH ROW EXECUTE FUNCTION kernel.deliver();

-- Events to record later. A row goes away when its event is recorded, or when
-- it is cancelled.
CREATE TABLE kernel.reminders (
    -- Becomes the uid of the event.
    id         uuid PRIMARY KEY,
    due_at     timestamptz NOT NULL,
    kind       text NOT NULL,
    version    int NOT NULL,
    object_id  uuid NOT NULL,
    data       jsonb NOT NULL,
    cause_id   uuid,
    root_id    uuid,
    depth      int NOT NULL,
    root_actor text NOT NULL
);
CREATE INDEX reminders_due_idx ON kernel.reminders (due_at, id);

-- Which tenant this database is that of, and its settings: a single row.
CREATE TABLE kernel.settings (
    -- Id of the tenant. The program checks it each time it opens a
    -- transaction: a wrong address never leads to the data of someone else.
    id       uuid PRIMARY KEY,
    only_row boolean NOT NULL DEFAULT true UNIQUE CHECK (only_row),
    -- Languages and customs open to the members, among those of the program.
    cultures text[] NOT NULL,
    -- The names given to things always exist in this one.
    culture  text NOT NULL,
    CHECK (culture = ANY (cultures))
);
SELECT kernel.track_table('kernel.settings');

CREATE TABLE kernel.roles (
    id          uuid PRIMARY KEY,
    name        text NOT NULL UNIQUE,
    -- Everything is allowed, including managing users.
    is_admin    boolean NOT NULL DEFAULT false,
    permissions text[] NOT NULL DEFAULT '{}'
);
SELECT kernel.track_table('kernel.roles');

-- People who have access, or had. The access itself is in the system database.
CREATE TABLE kernel.members (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Id of the person in the system database.
    user_id    uuid NOT NULL UNIQUE,
    -- Copy of the name of the person.
    name       text NOT NULL,
    role_id    uuid NOT NULL REFERENCES kernel.roles (id),
    active     boolean NOT NULL DEFAULT true,
    -- Chosen by the person. NULL follows their browser. Kept when the tenant
    -- closes it, in case it opens again.
    culture    text,
    created_at timestamptz NOT NULL DEFAULT now()
);
SELECT kernel.track_table('kernel.members', 'user_id');
