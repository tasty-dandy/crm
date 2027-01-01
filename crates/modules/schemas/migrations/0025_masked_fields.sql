-- Some texts, such as an IBAN, are only told in part: « •••• 0189 ». Whoever can see the whole
-- value asks for it, and the history says so.
ALTER TABLE schemas.fields
    ADD COLUMN masked boolean NOT NULL DEFAULT false,
    -- How many characters are told, the last ones.
    ADD COLUMN visible_characters int NOT NULL DEFAULT 4,
    -- The roles that can see the whole value. An administrator always can.
    ADD COLUMN seen_by uuid[] NOT NULL DEFAULT '{}',
    ADD CONSTRAINT fields_masked_check
        CHECK (NOT masked OR (type = 'text' AND NOT multiple AND column_name IS NOT NULL)),
    ADD CONSTRAINT fields_visible_characters_check CHECK (visible_characters BETWEEN 0 AND 8);

-- The same as `mask` in the kernel.
CREATE FUNCTION schemas.masked(value text, shown int) RETURNS text
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$
    SELECT CASE
        WHEN value IS NULL THEN NULL
        WHEN shown = 0 OR length(value) <= shown THEN '••••'
        ELSE '•••• ' || right(value, shown)
    END
$$;

-- Each time that a whole value was given. It never says which one.
CREATE TABLE schemas.shown_values (
    id         uuid PRIMARY KEY,
    -- The record: its type, and its id. No key can lead to any type.
    object     text NOT NULL,
    record_id  uuid NOT NULL,
    field_id   uuid NOT NULL,
    -- Name of the field then.
    labels     jsonb NOT NULL,
    -- Name of the service that got it. NULL for the person, or the program, who did it.
    service    jsonb,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON schemas.shown_values (record_id);
SELECT kernel.track_table('schemas.shown_values', 'record_id');
SELECT kernel.guard_records('schemas.shown_values');
