-- A value of a list is never erased: it is withdrawn, and can be put back.
ALTER TABLE schemas.list_values
    -- Who withdrew it, as in the events. Nobody knows for the former ones.
    ADD COLUMN archived_by text;

-- The rows where the values of a list are, for every column that holds one:
-- its table and the column, then the table of the records that this one hangs
-- from, with those in between. Without any between, it is this table itself.
CREATE FUNCTION schemas.held_in(of_list text)
RETURNS TABLE (table_name text, column_name text, owners text[])
LANGUAGE sql STABLE
AS $$
    SELECT h.table_name, h.column_name,
        -- The arguments of kernel.track_inner, each one ended by a zero.
        COALESCE((SELECT (string_to_array(encode(t.tgargs, 'escape'), '\000'))[1:t.tgnargs]
                  FROM pg_trigger t
                  WHERE t.tgrelid = h.table_name::regclass AND t.tgname = 'track_change'
                      AND t.tgfoid = 'kernel.track_inner'::regproc), '{}')
    FROM schemas.holders(of_list) h
$$;
