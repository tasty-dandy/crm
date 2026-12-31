-- A structure, or a list of them, without what is at this place. Each key of
-- the path is inside the one before, and lists are gone through.
CREATE FUNCTION schemas.without(value jsonb, path text[]) RETURNS jsonb
LANGUAGE sql IMMUTABLE
AS $$
    SELECT CASE
        WHEN jsonb_typeof(value) = 'array' THEN (
            SELECT COALESCE(jsonb_agg(schemas.without(item, path) ORDER BY rank), '[]')
            FROM jsonb_array_elements(value) WITH ORDINALITY items (item, rank))
        WHEN jsonb_typeof(value) <> 'object' OR NOT value ? path[1] THEN value
        WHEN cardinality(path) = 1 THEN value - path[1]
        ELSE jsonb_set(value, path[1:1], schemas.without(value -> path[1], path[2:]))
    END
$$;
