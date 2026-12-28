-- Events are now complete, mandatory and handed to the modules that listen.

ALTER TABLE kernel.events
    -- What tells an event from any other, for ever.
    ADD COLUMN uid uuid NOT NULL DEFAULT gen_random_uuid(),
    -- "contact.updated" is about a "contact". Also true of the former events.
    ADD COLUMN object_type text NOT NULL GENERATED ALWAYS AS (split_part(kind, '.', 1)) STORED,
    -- Form of the data given with the event. 0: before there was one.
    ADD COLUMN version int NOT NULL DEFAULT 0,
    -- Other objects concerned: [{"type": "account", "id": "..."}].
    ADD COLUMN related jsonb NOT NULL DEFAULT '[]',
    -- Last change known when the event was recorded. The state of the object is
    -- read up to it in the history tables, and never copied here.
    ADD COLUMN tracking_id bigint,
    -- The event whose handling led to this one, the first of all, the number of
    -- events between them, and who was at the origin.
    ADD COLUMN cause_id uuid,
    ADD COLUMN root_id uuid,
    ADD COLUMN depth int NOT NULL DEFAULT 0,
    ADD COLUMN root_actor text;
ALTER TABLE kernel.events ALTER COLUMN version DROP DEFAULT;
CREATE UNIQUE INDEX events_uid_idx ON kernel.events (tenant_id, uid);
CREATE INDEX events_operation_idx ON kernel.events (tenant_id, operation_id);

-- The event being handled, if any.
CREATE FUNCTION kernel.current_cause() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.cause_id', true), '')::uuid $$;

-- No change without an event: checked when the transaction ends, whatever the
-- way the rows were changed.
CREATE FUNCTION kernel.require_event() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM kernel.events e
                   WHERE e.tenant_id = NEW.tenant_id AND e.operation_id = NEW.operation_id) THEN
        RAISE EXCEPTION 'change of % without an event', NEW.table_name
            USING HINT = 'Call events::record in the same transaction.';
    END IF;
    RETURN NULL;
END
$$;
CREATE CONSTRAINT TRIGGER require_event AFTER INSERT ON kernel.tracking
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.actor <> 'migration' AND NEW.action <> 'snapshot')
    EXECUTE FUNCTION kernel.require_event();

-- What the modules of the program listen to, written when it starts. Common to
-- all tenants.
CREATE TABLE kernel.listeners (
    name   text PRIMARY KEY,
    kinds  text[] NOT NULL,
    active boolean NOT NULL DEFAULT true
);

-- Events still to be handled, by listener. A row goes away in the transaction
-- that handles it.
CREATE TABLE kernel.deliveries (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id       uuid NOT NULL REFERENCES kernel.tenants (id),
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
    UNIQUE (tenant_id, listener, event_id)
);
CREATE INDEX deliveries_object_idx
    ON kernel.deliveries (tenant_id, listener, object_id, event_id);
CREATE INDEX deliveries_due_idx
    ON kernel.deliveries (next_attempt_at) WHERE set_aside_at IS NULL;
SELECT kernel.protect_table('kernel.deliveries');

CREATE FUNCTION kernel.deliver() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    INSERT INTO kernel.deliveries (tenant_id, listener, event_id, object_id)
    SELECT NEW.tenant_id, l.name, NEW.id, NEW.entity_id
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
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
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
SELECT kernel.protect_table('kernel.reminders');

-- Lets the program find which tenants have something to handle, without
-- opening each of them in turn. It only reads: handling is done tenant by
-- tenant.
CREATE FUNCTION kernel.is_dispatching() RETURNS boolean
LANGUAGE sql STABLE
AS $$ SELECT COALESCE(current_setting('app.dispatching', true) = 'on', false) $$;
CREATE POLICY waiting_deliveries ON kernel.deliveries
    FOR SELECT USING (kernel.is_dispatching());
CREATE POLICY waiting_reminders ON kernel.reminders
    FOR SELECT USING (kernel.is_dispatching());
