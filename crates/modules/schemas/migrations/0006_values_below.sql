-- Keys of some values of a list, and of everything below them.
CREATE FUNCTION schemas.values_below(of_list text, keys text[]) RETURNS SETOF text
LANGUAGE sql STABLE
AS $$
    WITH RECURSIVE below AS (
        SELECT id, key FROM schemas.list_values WHERE list = of_list AND key = ANY (keys)
        UNION
        SELECT v.id, v.key FROM schemas.list_values v JOIN below b ON v.parent_id = b.id
    ) SELECT key FROM below
$$;
