-- How long the records of an object of the tenant are kept, and since when. Nothing: they stay
-- for ever.
ALTER TABLE schemas.objects
    ADD COLUMN retention_years int CHECK (retention_years BETWEEN 1 AND 10),
    -- `extended.` then the key of a date of the record. Nothing: since its last activity.
    ADD COLUMN retention_from text,
    ADD CONSTRAINT objects_retention_check
        CHECK (retention_from IS NULL OR retention_years IS NOT NULL);

-- A record whose time has come is anonymised, for good: see the contacts. Nobody changes it any
-- more, nor what it has in the linked tables.
DO $$
DECLARE
    one record;
BEGIN
    FOR one IN SELECT 'm_' || module || '.' || key AS name FROM schemas.objects ORDER BY id LOOP
        EXECUTE format('ALTER TABLE %s ADD COLUMN anonymised_at timestamptz,
                                       ADD COLUMN anonymised_by text', one.name::regclass);
        EXECUTE format('CREATE TRIGGER refuse_anonymised BEFORE UPDATE OR DELETE ON %s
                        FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised()',
                       one.name::regclass);
    END LOOP;
END
$$;

-- The tables linked to these objects, by what they lead to.
DO $$
DECLARE
    one record;
BEGIN
    FOR one IN
        SELECT c.oid::regclass AS name, tn.nspname || '.' || t.relname AS object
        FROM pg_constraint k
            JOIN pg_class c ON c.oid = k.conrelid
            JOIN pg_namespace n ON n.oid = c.relnamespace
            JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.conkey[1]
            JOIN pg_class t ON t.oid = k.confrelid
            JOIN pg_namespace tn ON tn.oid = t.relnamespace
            JOIN schemas.objects o ON tn.nspname || '.' || t.relname = 'm_' || o.module || '.' || o.key
        WHERE k.contype = 'f' AND starts_with(n.nspname, 'm_') AND cardinality(k.conkey) = 1
            AND a.attname = 'record_id'
        ORDER BY 1
    LOOP
        EXECUTE format('CREATE TRIGGER refuse_anonymised BEFORE INSERT OR UPDATE OR DELETE ON %s
                        FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised(%L, ''record_id'')',
                       one.name, one.object);
    END LOOP;
END
$$;
