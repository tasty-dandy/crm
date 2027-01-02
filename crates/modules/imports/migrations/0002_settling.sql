-- The refused rows are settled after their file: corrected, tried again, or given up.
ALTER TABLE imports.runs
    ADD COLUMN abandoned        int NOT NULL DEFAULT 0,
    -- Some of its refused rows are being tried again, all together: how many, then what
    -- became of them. `state` stays as it was.
    ADD COLUMN retrying         boolean NOT NULL DEFAULT false,
    ADD COLUMN retried          int NOT NULL DEFAULT 0,
    ADD COLUMN retried_entered  int NOT NULL DEFAULT 0,
    ADD COLUMN retried_refused  int NOT NULL DEFAULT 0,
    -- Even those whose record changed since the file.
    ADD COLUMN retried_anyway   boolean NOT NULL DEFAULT false,
    ADD COLUMN retried_at       timestamptz,
    ADD COLUMN retried_by       text,
    ADD COLUMN retried_with     uuid,
    -- Why it did not go on to the end, as in a refusal.
    ADD COLUMN retry_stopped    jsonb;
CREATE INDEX runs_retrying_idx ON imports.runs (worked_at) WHERE retrying;

ALTER TABLE imports.rows
    DROP CONSTRAINT rows_state_check,
    ADD CONSTRAINT rows_state_check CHECK (state IN
        ('waiting', 'created', 'updated', 'unchanged', 'refused', 'retrying', 'abandoned')),
    -- When it was tried again, or given up: these are undone before the others.
    ADD COLUMN settled_at   timestamptz,
    ADD COLUMN abandoned_by text;
CREATE INDEX rows_settled_idx ON imports.rows (run_id, settled_at) WHERE settled_at IS NOT NULL;
-- Which row of the file already wrote a record.
CREATE INDEX rows_record_idx ON imports.rows (run_id, record_id) WHERE record_id IS NOT NULL;
