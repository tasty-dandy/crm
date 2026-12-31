-- The events that a tenant makes, « event.installation_requested »: something of the
-- program sends one, with values and maybe with the record that it is about.
ALTER TABLE kernel.events
    -- Without a record, such an event is about nothing else.
    ALTER COLUMN entity_id DROP NOT NULL,
    -- Type of the record of such an event: its name does not tell it.
    ADD COLUMN entity_type text,
    ADD CONSTRAINT events_entity_check CHECK (
        CASE split_part(kind, '.', 1)
            WHEN 'event' THEN (entity_id IS NULL) = (entity_type IS NULL) AND payload IS NOT NULL
            ELSE entity_id IS NOT NULL AND entity_type IS NULL
        END);
CREATE INDEX events_entity_type_idx ON kernel.events (entity_type, occurred_at, id)
    WHERE entity_type IS NOT NULL;

CREATE OR REPLACE FUNCTION kernel.deliver() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    listener record;
    wanted boolean;
BEGIN
    FOR listener IN
        SELECT l.name, l.chosen_by FROM kernel.listeners l
        WHERE l.active AND (NEW.kind = ANY (l.kinds) OR l.chosen_by IS NOT NULL)
    LOOP
        wanted := true;
        IF listener.chosen_by IS NOT NULL THEN
            EXECUTE format('SELECT %s($1)', listener.chosen_by::regproc)
                INTO wanted USING NEW.kind;
        END IF;
        IF wanted THEN
            -- One without a record waits behind no other.
            INSERT INTO kernel.deliveries (listener, event_id, object_id)
            VALUES (listener.name, NEW.id, COALESCE(NEW.entity_id, NEW.uid));
        END IF;
    END LOOP;
    RETURN NULL;
END
$$;
