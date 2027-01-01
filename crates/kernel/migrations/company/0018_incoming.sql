-- The messages that other programs send to the tenant. Each one makes an event,
-- « incoming.boutique-paris/v1/commande.creee », or « incoming.unknown » when nobody
-- knows which kind of message it is. What it holds is not in the event, that nothing can
-- ever change: it may be about people, and has to be erased one day.
ALTER TABLE kernel.events
    DROP CONSTRAINT events_entity_check,
    ADD CONSTRAINT events_entity_check CHECK (
        CASE split_part(kind, '.', 1)
            WHEN 'event' THEN (entity_id IS NULL) = (entity_type IS NULL) AND payload IS NOT NULL
            WHEN 'incoming' THEN entity_id IS NULL AND entity_type IS NULL AND payload IS NULL
            ELSE entity_id IS NOT NULL AND entity_type IS NULL
        END);

CREATE TABLE kernel.incoming (
    event_id         uuid PRIMARY KEY REFERENCES kernel.events (uid),
    received_at      timestamptz NOT NULL DEFAULT now(),
    service_id       uuid NOT NULL,
    -- Who sends, and with which contract, by the keys that they had that day.
    sender           text NOT NULL,
    contract_id      text NOT NULL,
    -- NULL when the contract has no such message, or when it does not say which one it is.
    contract_version text,
    method           text,
    -- Why nothing can be done with it: {"reason": "off_contract", …}.
    error            jsonb,
    -- As it was received, with the fields of the CRM. NULL once erased.
    content          jsonb CHECK (jsonb_typeof(content) = 'object'),
    CHECK ((method IS NULL) = (contract_version IS NULL)),
    CHECK (method IS NOT NULL OR error IS NOT NULL)
);
CREATE INDEX incoming_sender_idx ON kernel.incoming (sender, received_at);
CREATE INDEX incoming_contract_idx ON kernel.incoming (contract_id, received_at);
CREATE INDEX incoming_method_idx ON kernel.incoming (method, received_at);

-- What can be asked for among them, without reading them all.
CREATE TABLE kernel.incoming_sources (
    sender           text NOT NULL,
    contract_id      text NOT NULL,
    contract_version text,
    method           text,
    UNIQUE NULLS NOT DISTINCT (sender, contract_id, contract_version, method)
);

-- The same as before, but for the messages: what reacts to a change made in the CRM has
-- nothing to do with them, whatever it chose to listen to.
CREATE OR REPLACE FUNCTION kernel.deliver() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    listener record;
    wanted boolean;
BEGIN
    IF NEW.object_type = 'incoming' THEN
        RETURN NULL;
    END IF;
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
