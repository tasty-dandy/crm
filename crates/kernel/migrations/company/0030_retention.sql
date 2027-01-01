-- How long the messages received are kept as they came. What is about people in them goes
-- at a date, counted from the day when they came.
ALTER TABLE kernel.incoming
    -- The settings that it was judged with, in short: what is about people in it, and for
    -- how long. Another value than the one of now: it is to be judged again.
    ADD retention_rule text NOT NULL DEFAULT '';
CREATE INDEX incoming_rule_idx
    ON kernel.incoming (service_id, contract_version, retention_rule);
-- Those that nobody judged yet.
CREATE INDEX incoming_unjudged_idx ON kernel.incoming (event_id) WHERE retention_rule = '';

-- The messages that have something about people, or something that their contract does not
-- describe: nobody knows what it is. The others are not here.
-- Not `kernel.tracking`: nothing ever changes there, and these dates do.
CREATE TABLE kernel.incoming_retention (
    event_id    uuid PRIMARY KEY REFERENCES kernel.incoming (event_id),
    due_at      timestamptz NOT NULL,
    -- What is done then.
    action      text NOT NULL CHECK (action IN ('anonymise', 'erase')),
    -- Where it is in the message: [["client", "email"], ["lines", null, "name"]]. `null` is
    -- each row of a list, or each value of an object whose names are free.
    marked      jsonb NOT NULL CHECK (jsonb_typeof(marked) = 'array'),
    -- The same for what the contract does not describe. [[]] is the whole message. Emptied
    -- once it is done: whoever sends chose these names.
    undescribed jsonb NOT NULL CHECK (jsonb_typeof(undescribed) = 'array'),
    -- What was done, and when for the last time.
    done        text CHECK (done IN ('anonymised', 'erased')),
    done_at     timestamptz,
    CHECK ((done IS NULL) = (done_at IS NULL))
);
CREATE INDEX incoming_retention_due_idx ON kernel.incoming_retention (due_at, event_id)
    WHERE done_at IS NULL;

-- A message without what is at these places. `places`: {"names": {"client": {"names":
-- {"email": {"end": "empty"}}}}, "each": …}, where `end` is `empty` for a value that
-- becomes null, or `gone` for one that goes with its name. `each` can have both: a row is a
-- text, and another holds names. The numbers stay as they were
-- written.
CREATE FUNCTION kernel.emptied(content jsonb, places jsonb) RETURNS jsonb
LANGUAGE plpgsql IMMUTABLE
AS $$
DECLARE
    result jsonb := content;
    place record;
BEGIN
    -- In a list, or under a free name: its place stays, and what it holds is told for itself.
    IF places ? 'end' AND jsonb_typeof(content) NOT IN ('object', 'array') THEN
        RETURN 'null';
    END IF;
    IF jsonb_typeof(content) = 'array' THEN
        IF places ? 'each' THEN
            SELECT COALESCE(jsonb_agg(kernel.emptied(item, places -> 'each') ORDER BY rank), '[]')
            INTO result FROM jsonb_array_elements(content) WITH ORDINALITY AS items (item, rank);
        END IF;
        RETURN result;
    END IF;
    IF jsonb_typeof(content) <> 'object' THEN
        RETURN content;
    END IF;
    IF places ? 'each' THEN
        SELECT COALESCE(jsonb_object_agg(key, kernel.emptied(value, places -> 'each')), '{}')
        INTO result FROM jsonb_each(content);
    END IF;
    FOR place IN SELECT key, value FROM jsonb_each(places -> 'names') WHERE content ? key LOOP
        result := CASE place.value ->> 'end'
            WHEN 'gone' THEN result - place.key
            WHEN 'empty' THEN result || jsonb_build_object(place.key, NULL)
            ELSE result || jsonb_build_object(place.key,
                     kernel.emptied(result -> place.key, place.value)) END;
    END LOOP;
    RETURN result;
END
$$;
