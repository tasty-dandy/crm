-- Names have one version per language: {"fr": "Effectif", "en": "Headcount"}.
-- So far, everything was typed in French.
ALTER TABLE schemas.fields
    ALTER COLUMN label TYPE jsonb USING jsonb_build_object('fr', label);
ALTER TABLE schemas.fields RENAME COLUMN label TO labels;

-- A choice keeps the same value in the records, whatever its names:
-- [{"value": "sme", "labels": {"fr": "PME", "en": "SME"}}].
CREATE FUNCTION schemas.named_choices(options text[]) RETURNS jsonb
LANGUAGE sql IMMUTABLE
AS $$
    SELECT COALESCE(jsonb_agg(
        jsonb_build_object('value', name, 'labels', jsonb_build_object('fr', name))
        ORDER BY position), '[]')
    FROM unnest(options) WITH ORDINALITY o (name, position)
$$;
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_check1,
    ALTER COLUMN options TYPE jsonb USING schemas.named_choices(options),
    ADD CONSTRAINT fields_options_check
        CHECK ((type = 'choice') = (jsonb_array_length(options) > 0));
DROP FUNCTION schemas.named_choices(text[]);
