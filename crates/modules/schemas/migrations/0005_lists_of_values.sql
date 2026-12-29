-- The choices of a property become a list of values, like those of the modules.
-- The properties that were a choice stay as texts, with what the records have.
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_type_check,
    DROP COLUMN options;
UPDATE schemas.fields SET type = 'text' WHERE type = 'choice';
ALTER TABLE schemas.fields
    ADD CONSTRAINT fields_type_check
        CHECK (type IN ('text', 'number', 'boolean', 'date', 'list', 'object')),
    -- Key of the list whose values can be chosen. The records hold the key of a
    -- value: see the function schemas.holders.
    ADD COLUMN list text
        CONSTRAINT fields_list_fkey REFERENCES schemas.lists (key) DEFERRABLE,
    ADD CONSTRAINT fields_list_check CHECK ((type = 'list') = (list IS NOT NULL));

-- A list without a module is one that the tenant made. There is no dot in its
-- key: a module can never have the same.
ALTER TABLE schemas.lists
    ALTER COLUMN module DROP NOT NULL,
    DROP CONSTRAINT lists_check,
    ADD CONSTRAINT lists_key_check CHECK (CASE
        WHEN module IS NULL THEN key ~ '^[a-z0-9_]+$'
        ELSE starts_with(key, module || '.')
    END);

-- A version of the settings writes them in any order.
ALTER TABLE schemas.list_values ALTER CONSTRAINT list_values_list_fkey DEFERRABLE;

-- What a name gives as a key: lowercase letters, digits and underscores.
CREATE FUNCTION schemas.plain_key(name text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT NULLIF(btrim(left(btrim(regexp_replace(
        schemas.plain_label(name), '[^a-z0-9]+', '_', 'g'), '_'), 50), '_'), '')
$$;

CREATE OR REPLACE FUNCTION schemas.new_key(of_list text, name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'value');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM schemas.list_values v WHERE v.list = of_list AND v.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;

-- The same for a list of the tenant.
CREATE FUNCTION schemas.new_list_key(name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'list');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM schemas.lists l WHERE l.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;

-- Every column that holds values of a list, whoever made it. Each one has a
-- foreign key to (list, key), whose first column always holds the same list,
-- by default.
CREATE FUNCTION schemas.holders(of_list text) RETURNS TABLE (table_name text, column_name text)
LANGUAGE sql STABLE
AS $$
    SELECT format('%I.%I', n.nspname, t.relname), quote_ident(held.attname)
    FROM pg_constraint c
        JOIN pg_class t ON t.oid = c.conrelid
        JOIN pg_namespace n ON n.oid = t.relnamespace
        JOIN pg_attrdef list ON list.adrelid = c.conrelid AND list.adnum = c.conkey[1]
        JOIN pg_attribute held ON held.attrelid = c.conrelid AND held.attnum = c.conkey[2]
    WHERE c.contype = 'f' AND c.confrelid = 'schemas.list_values'::regclass
        AND pg_get_expr(list.adbin, list.adrelid) = quote_literal(of_list) || '::text'
    ORDER BY 1, 2
$$;
