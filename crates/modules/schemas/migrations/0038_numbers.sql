-- A field that the CRM fills in with a number of its own: its counter, and the rule that
-- writes it.
ALTER TABLE schemas.fields
    ADD COLUMN numbering jsonb,
    ADD CONSTRAINT fields_numbering_check CHECK (numbering IS NULL OR
        (type = 'text' AND column_name IS NOT NULL AND NOT multiple AND NOT required
         AND NOT masked AND NOT needs_approval AND formula IS NULL AND norm IS NULL));
-- Two fields never have the same one: both would skip numbers.
CREATE UNIQUE INDEX fields_counter_idx ON schemas.fields ((numbering ->> 'counter'))
    WHERE numbering IS NOT NULL;

-- Where each counter is. These are no settings: each environment has its own, and nothing
-- takes it back.
CREATE TABLE schemas.counters (
    key  text PRIMARY KEY,
    next bigint NOT NULL CHECK (next >= 0)
);

-- The numbers kept for the records that were there before their field was numbered, until all
-- of them have one: those that are made meanwhile come after.
CREATE TABLE schemas.kept_numbers (
    field_id uuid PRIMARY KEY,
    next     bigint NOT NULL,
    -- This one is not kept.
    until    bigint NOT NULL
);
