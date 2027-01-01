-- What a message is about: the order C-1042. It is worked out just after the message is
-- kept, by a script of the tenant that runs apart: whoever sends does not wait for it.
ALTER TABLE kernel.incoming
    -- How, as it was set when the message came: {"expression": "$.numero", "shorten":
    -- false, "personal": false}. NULL when nothing was set.
    ADD identifying jsonb CHECK (jsonb_typeof(identifying) = 'object'),
    -- It is still to be worked out, at that time at the soonest: nothing is done with the
    -- message meanwhile. NULL otherwise.
    ADD identify_at timestamptz,
    -- Once erased, there is nothing left to work it out from.
    ADD CHECK (identify_at IS NULL OR (identifying IS NOT NULL AND content IS NOT NULL));
CREATE INDEX incoming_identify_idx ON kernel.incoming (identify_at) WHERE identify_at IS NOT NULL;
-- The identifier itself is in the message, and nowhere else: erasing one erases the other.
-- Two that are not the same can have the same short form: it is looked for here.
CREATE INDEX incoming_short_idx ON kernel.incoming (sender, (content ->> '_external_id'))
    WHERE content ? '_external_id_full';
