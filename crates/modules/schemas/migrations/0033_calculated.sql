-- A field that is worked out from others: its pieces, as people put them together. Its column
-- has the last result, so that it is sorted, filtered and searched like any other.
ALTER TABLE schemas.fields
    ADD COLUMN formula jsonb,
    ADD CONSTRAINT fields_formula_check CHECK (formula IS NULL OR
        (column_name IS NOT NULL AND NOT multiple AND NOT required AND NOT needs_approval
         AND NOT only_one AND norm IS NULL AND minimum IS NULL AND maximum IS NULL
         AND type IN ('text', 'number', 'date', 'boolean')));
CREATE INDEX fields_formula_idx ON schemas.fields (id) WHERE formula IS NOT NULL;

-- The tables whose fields are worked out, and how far it went since the way to do it changed.
-- Like the two tables below, it can be made again.
CREATE TABLE schemas.computed (
    -- Name of the table among those that have properties.
    target    text PRIMARY KEY,
    -- Of all that gives the results.
    signature text NOT NULL,
    -- The last row done. All of them are once `done`.
    cursor    uuid,
    done      boolean NOT NULL DEFAULT false
);

-- When this was last looked at. At most one row.
CREATE TABLE schemas.calculation (
    only_one boolean PRIMARY KEY DEFAULT true CHECK (only_one),
    -- False once a setting changes.
    checked  boolean NOT NULL,
    -- Where the company is: what depends on the day is worked out again the next one.
    day      date NOT NULL,
    -- The last version of the settings that was applied.
    applied  bigint NOT NULL
);

-- What changed somewhere else, that some rows read. Only added to, for nobody to wait.
CREATE TABLE schemas.to_compute (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    target      text NOT NULL,
    -- The rows whose column has this record. NULL for the row with this id.
    column_name text,
    record_id   uuid NOT NULL,
    -- The last row done.
    cursor      uuid
);

-- The rows of a table that the current operation changed: all of them, or those where one of
-- these columns is not what it was before.
CREATE FUNCTION schemas.changed_rows(source text, columns text[]) RETURNS SETOF uuid
LANGUAGE plpgsql STABLE
AS $$
BEGIN
    IF columns IS NULL THEN
        RETURN QUERY SELECT DISTINCT row_id FROM kernel.tracking
            WHERE operation_id = kernel.current_operation() AND table_name = source;
        RETURN;
    END IF;
    RETURN QUERY EXECUTE format(
        'SELECT c.row_id FROM (SELECT row_id, min(id) AS first, max(id) AS last
                               FROM kernel.tracking
                               WHERE operation_id = kernel.current_operation()
                                   AND table_name = $1 GROUP BY row_id) c
              JOIN %1$s_history now ON now.tracking_id = c.last
              LEFT JOIN LATERAL (SELECT data FROM %1$s_history b
                                 WHERE b.row_id = c.row_id AND b.tracking_id < c.first
                                 ORDER BY b.tracking_id DESC LIMIT 1) before ON true
         WHERE EXISTS (SELECT FROM unnest($2) name
                       WHERE before.data -> name IS DISTINCT FROM now.data -> name)', source)
        USING source, columns;
END
$$;

-- The records that the rows changed by the current operation belong to, or did: what this
-- column of theirs has, and had.
CREATE FUNCTION schemas.changed_owners(source text, owner text) RETURNS SETOF uuid
LANGUAGE plpgsql STABLE
AS $$
BEGIN
    RETURN QUERY EXECUTE format(
        'WITH changed AS (SELECT row_id, min(id) AS first, max(id) AS last FROM kernel.tracking
                          WHERE operation_id = kernel.current_operation() AND table_name = $1
                          GROUP BY row_id)
         SELECT DISTINCT (h.data ->> $2)::uuid
         FROM changed c CROSS JOIN LATERAL (
             SELECT data FROM %1$s_history WHERE row_id = c.row_id
                 AND tracking_id BETWEEN c.first AND c.last
             UNION ALL
             (SELECT data FROM %1$s_history WHERE row_id = c.row_id AND tracking_id < c.first
              ORDER BY tracking_id DESC LIMIT 1)) h
         WHERE h.data ->> $2 IS NOT NULL', source)
        USING source, owner;
END
$$;
