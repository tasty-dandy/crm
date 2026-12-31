-- A listener can choose its events by itself, among all of them: this function of its
-- module, asked in the transaction that records an event, says whether it wants one of
-- this name. It sees the settings as they are then.
ALTER TABLE kernel.listeners ADD chosen_by text;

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
            INSERT INTO kernel.deliveries (listener, event_id, object_id)
            VALUES (listener.name, NEW.id, NEW.entity_id);
        END IF;
    END LOOP;
    RETURN NULL;
END
$$;

-- The history of a record also tells what follows it.
CREATE INDEX events_related_idx ON kernel.events USING gin (related jsonb_path_ops)
    WHERE related <> '[]';
