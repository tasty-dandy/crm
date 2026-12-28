CREATE TABLE schemas.schemas (
    id          uuid PRIMARY KEY,
    -- Type of record it extends, e.g. "accounts": one schema for each. NULL for
    -- a schema that only describes a structure nested in others.
    target      text UNIQUE,
    name        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);
SELECT kernel.track_table('schemas.schemas');

-- A field that a record uses is archived, never deleted: its values keep a
-- meaning.
CREATE TABLE schemas.fields (
    id               uuid PRIMARY KEY,
    schema_id        uuid NOT NULL REFERENCES schemas.schemas (id),
    key              text NOT NULL,
    -- Column of the table of the records that holds its values. Made from the
    -- key, never changed and never given to another field. NULL for a field of
    -- a nested structure, whose values are inside those of another one.
    column_name      text,
    -- One version per language: {"fr": "Effectif", "en": "Headcount"}.
    labels           jsonb NOT NULL,
    type             text NOT NULL
        CHECK (type IN ('text', 'number', 'boolean', 'date', 'choice', 'object')),
    multiple         boolean NOT NULL,
    required         boolean NOT NULL,
    -- A choice keeps the same value in the records, whatever its names:
    -- [{"value": "sme", "labels": {"fr": "PME", "en": "SME"}}].
    options          jsonb NOT NULL,
    nested_schema_id uuid REFERENCES schemas.schemas (id),
    position         int NOT NULL,
    archived_at      timestamptz,
    UNIQUE (schema_id, key),
    UNIQUE (schema_id, column_name),
    CHECK ((type = 'object') = (nested_schema_id IS NOT NULL)),
    CHECK ((type = 'choice') = (jsonb_array_length(options) > 0))
);
SELECT kernel.track_table('schemas.fields', 'schema_id');

-- Two labels that only differ by case, accents or spaces are the same name.
CREATE FUNCTION schemas.plain_label(label text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT regexp_replace(
        lower(regexp_replace(normalize(btrim(label), NFD), '[\u0300-\u036f]', '', 'g')),
        '\s+', ' ', 'g')
$$;
