-- What a trial would make of each record, to look at it before anything is imported.
ALTER TABLE imports.rows
    -- All that the record would have, by key. `before` has what the fields that would change
    -- have now. Masked values are only there in part.
    ADD COLUMN after      jsonb,
    -- Keys of the fields of `after` that someone else would have to accept first.
    ADD COLUMN waits      text[],
    -- The last event of the record then: a later one says that it changed since.
    ADD COLUMN last_event bigint;
