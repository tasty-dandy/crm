-- Rows that look like records, or like a row before them, for a rule that is not sure. A person
-- says what becomes of each one: until then it is set aside.
ALTER TABLE imports.runs
    -- Those that wait for it.
    ADD COLUMN alike         int NOT NULL DEFAULT 0,
    -- Of those that were tried again, all together.
    ADD COLUMN retried_alike int NOT NULL DEFAULT 0,
    -- Someone is there to say it. Otherwise its rows are written, and what they look like is
    -- told.
    ADD COLUMN asks          boolean NOT NULL DEFAULT false;
-- The trials that are there were sent by people, most of them, and are kept for a week.
UPDATE imports.runs SET asks = actor LIKE 'user:%' AND connection IS NULL;

ALTER TABLE imports.rows
    DROP CONSTRAINT rows_state_check,
    ADD CONSTRAINT rows_state_check CHECK (state IN ('waiting', 'created', 'updated',
        'unchanged', 'refused', 'retrying', 'abandoned', 'alike')),
    -- What the row looked like when it was last tried, the nearest first, and the first row of
    -- the file that it looks like: {"near": [{"rule", "record", "owner"}], "row": 3}. Only ids:
    -- names and values are read when they are told.
    ADD COLUMN alike        jsonb,
    ADD COLUMN choice       text CHECK (choice IN ('create', 'update', 'skip')),
    -- The record to update, and its last event then: a later one says that it changed since.
    ADD COLUMN chosen       uuid,
    ADD COLUMN chosen_event bigint,
    ADD COLUMN chosen_by    text,
    ADD CONSTRAINT rows_chosen_check CHECK ((choice = 'update') = (chosen IS NOT NULL));
CREATE INDEX rows_alike_idx ON imports.rows (run_id, number) WHERE alike IS NOT NULL;

-- What the rules that are not sure compare in the rows that were tried, as schemas.alike has it
-- for the records: it finds the rows of a file that look like each other. Emptied with
-- imports.keys, once the file is done.
CREATE TABLE imports.looks (
    run_id uuid NOT NULL REFERENCES imports.runs (id) ON DELETE CASCADE,
    number int NOT NULL,
    rule   uuid NOT NULL,
    -- Of the record, or of what goes with it.
    record uuid NOT NULL,
    rank   int NOT NULL,
    same   bytea NOT NULL,
    wholes text[] NOT NULL,
    cut    text[] NOT NULL,
    keys   bigint[] NOT NULL,
    PRIMARY KEY (run_id, number, rule, record, rank)
);
CREATE INDEX looks_keys_idx ON imports.looks USING gin (keys) WITH (fastupdate = off);

-- The first row of the file that is like this one and comes before it. The keys are looked up
-- alone, and first: while a file begins, nothing tells PostgreSQL how many rows it will have,
-- and it would read all of them each time.
CREATE FUNCTION imports.first_alike(run uuid, this int) RETURNS int
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    mine imports.looks;
    wanted bigint[];
    hit record;
    first int;
BEGIN
    FOR mine IN
        SELECT * FROM imports.looks l WHERE l.run_id = run AND l.number = this AND l.rank = 1
    LOOP
        wanted := schemas.keys_near(schemas.salt_of(mine.rule, 1, mine.same), mine.wholes,
                                    mine.cut);
        -- The first ones are compared first: many rows can look like each other.
        FOR hit IN
            WITH hits AS MATERIALIZED (
                SELECT l.run_id, l.number, l.rule, l.record, l.rank, l.same
                FROM imports.looks l WHERE l.keys && wanted)
            SELECT h.number, h.record FROM hits h
            WHERE h.run_id = run AND h.rule = mine.rule AND h.rank = 1 AND h.same = mine.same
                AND h.number < LEAST(this, first)
            ORDER BY h.number
        LOOP
            -- Each text of the rule is near.
            IF NOT EXISTS (
                SELECT FROM imports.looks m
                     LEFT JOIN imports.looks o ON o.run_id = run AND o.number = hit.number
                         AND o.rule = m.rule AND o.record = hit.record AND o.rank = m.rank
                WHERE m.run_id = run AND m.number = this AND m.rule = mine.rule
                    AND m.record = mine.record
                    AND schemas.how_near(m.wholes, m.cut, o.wholes, o.cut) IS NULL)
            THEN
                first := hit.number;
                EXIT;
            END IF;
        END LOOP;
    END LOOP;
    RETURN first;
END
$$;
