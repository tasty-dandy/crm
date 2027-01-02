-- The event that a result follows. None when only the settings changed it: nobody is told.
ALTER TABLE schemas.to_compute ADD COLUMN cause_id uuid;
CREATE INDEX to_compute_record_idx ON schemas.to_compute (record_id, target);

-- Whether what changes is told: the day is another one, and nothing else.
ALTER TABLE schemas.computed ADD COLUMN tells boolean NOT NULL DEFAULT false;

-- What leads to a record is found from it: the links that are there already, as the next ones.
-- No other property is an id.
DO $$
DECLARE
    one record;
BEGIN
    FOR one IN
        SELECT a.attrelid::regclass AS table_name, a.attname AS column_name
        FROM pg_attribute a
        JOIN pg_class c ON c.oid = a.attrelid AND c.relkind = 'r'
        WHERE a.attname LIKE 'x\_%' AND a.atttypid = 'uuid'::regtype AND NOT a.attisdropped
          AND NOT EXISTS (SELECT FROM pg_index i
                          WHERE i.indrelid = a.attrelid AND i.indkey[0] = a.attnum)
    LOOP
        EXECUTE format('CREATE INDEX ON %s (%I)', one.table_name, one.column_name);
    END LOOP;
END $$;
