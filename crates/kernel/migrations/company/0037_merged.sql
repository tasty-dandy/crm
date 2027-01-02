-- The records that were merged into another one of the same type. Each one stays, archived,
-- and nothing is done with it any more: whatever looks for it finds the one that was kept.
-- A merge cannot be undone: nothing ever changes there.
CREATE TABLE kernel.merged (
    record_id uuid PRIMARY KEY,
    -- Type of both.
    object    text NOT NULL,
    -- That one can have been merged since: see `kernel.kept`.
    into_id   uuid NOT NULL CHECK (into_id <> record_id),
    merged_at timestamptz NOT NULL DEFAULT now(),
    merged_by text NOT NULL DEFAULT kernel.current_actor()
);
CREATE INDEX merged_into_idx ON kernel.merged (into_id);

-- The record that stands for this one today: itself, unless it was merged. None ever leads back
-- to itself: a merged record is never merged again, nor into.
CREATE FUNCTION kernel.kept(record uuid) RETURNS uuid
LANGUAGE sql STABLE
AS $$
    WITH RECURSIVE way (id, rank) AS (
        SELECT record, 0
        UNION ALL
        SELECT m.into_id, way.rank + 1 FROM way JOIN kernel.merged m ON m.record_id = way.id
    )
    SELECT id FROM way ORDER BY rank DESC LIMIT 1
$$;
