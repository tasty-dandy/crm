-- The name of a section is shown on the screen: it is one in each language, and was
-- typed in that of the tenant. See `layout::upgrade`, that does the same in the
-- settings that were kept.
CREATE FUNCTION pg_temp.with_labels(part jsonb, language text) RETURNS jsonb
LANGUAGE plpgsql AS $$
BEGIN
    IF jsonb_typeof(part) = 'array' THEN
        RETURN (
            SELECT COALESCE(jsonb_agg(pg_temp.with_labels(value, language) ORDER BY place), '[]')
            FROM jsonb_array_elements(part) WITH ORDINALITY AS every (value, place)
        );
    ELSIF jsonb_typeof(part) <> 'object' THEN
        RETURN part;
    END IF;
    SELECT COALESCE(jsonb_object_agg(key, pg_temp.with_labels(value, language)), '{}')
        INTO part FROM jsonb_each(part);
    -- Nothing else is arranged and has a width.
    IF part ?& '{name,width,arrangement}' THEN
        RETURN part - 'name'
            || jsonb_build_object('labels', jsonb_build_object(language, part -> 'name'));
    END IF;
    RETURN part;
END $$;
UPDATE widgets.layouts l SET definition = now.definition
FROM kernel.settings s, widgets.layouts before,
    LATERAL (SELECT pg_temp.with_labels(before.definition, split_part(s.culture, '-', 1)))
        now (definition)
WHERE before.id = l.id AND now.definition <> l.definition;
DROP FUNCTION pg_temp.with_labels(jsonb, text);
