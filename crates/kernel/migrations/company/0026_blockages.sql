-- A message in error keeps those that came after it about the same thing: done before it,
-- they would be undone when it is done at last. Someone corrects what was wrong and asks
-- for it again, or gives it up.
ALTER TABLE kernel.incoming
    -- What it is about, as its content says: it goes when the content is erased, and
    -- nobody has to read the whole content to know it.
    ADD external_id text GENERATED ALWAYS AS (content ->> '_external_id') STORED,
    -- Someone asked for it again: it is checked with the settings of now, at that time at
    -- the soonest. It is still in error meanwhile.
    ADD replay_at timestamptz,
    -- Someone gave it up, and who: nothing will ever be done with it.
    ADD abandoned_at timestamptz,
    ADD abandoned_by text,
    ADD CHECK (replay_at IS NULL OR (error IS NOT NULL AND content IS NOT NULL)),
    ADD CHECK (abandoned_at IS NULL OR (error IS NOT NULL AND replay_at IS NULL)),
    ADD CHECK ((abandoned_at IS NULL) = (abandoned_by IS NULL));
-- All that came about the same thing, in order.
CREATE INDEX incoming_about_idx ON kernel.incoming (sender, external_id, received_at, event_id)
    WHERE external_id IS NOT NULL;
-- Those that keep others: looked for each time that one is done.
CREATE INDEX incoming_before_idx ON kernel.incoming (sender, external_id, received_at, event_id)
    WHERE (process_at IS NOT NULL OR error IS NOT NULL) AND abandoned_at IS NULL;
CREATE INDEX incoming_error_idx ON kernel.incoming (received_at, event_id)
    WHERE error IS NOT NULL AND abandoned_at IS NULL;
CREATE INDEX incoming_replay_idx ON kernel.incoming (replay_at) WHERE replay_at IS NOT NULL;
