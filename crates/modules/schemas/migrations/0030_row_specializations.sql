-- A specialization can also be about the rows of a table linked to the object, or about a
-- link: full name of this table. None for the records themselves. It has the same object as
-- that table, and no other specialization in between.
ALTER TABLE schemas.linked_tables
    ADD COLUMN host text,
    ADD CONSTRAINT linked_tables_host_check
        CHECK (host IS NULL OR (kind = 'specialization' AND host <> ''));

-- The name of a linked table, without its module: see `Linked::table`, which makes it.
CREATE FUNCTION schemas.linked_name(object text, key text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT CASE WHEN length(whole) <= 40 THEN whole
        ELSE left(whole, 31) || '_' || left(encode(
            sha256(convert_to(named || '.' || key, 'UTF8')), 'hex'), 8) END
    FROM (SELECT CASE WHEN object LIKE 'm\_%' THEN split_part(object, '.', 2)
                      ELSE 'base__' || object END AS named) n,
         LATERAL (SELECT named || '__' || key AS whole) w
$$;

-- When the linked table with this name was put aside, with its object or by itself.
CREATE FUNCTION schemas.linked_archived_at(name text) RETURNS timestamptz
LANGUAGE sql STABLE
AS $$
    SELECT coalesce(l.archived_at, (
        SELECT o.archived_at FROM schemas.objects o
        WHERE l.object = 'm_' || o.module || '.' || o.key))
    FROM schemas.linked_tables l
    WHERE name = 'm_' || l.module || '.' || schemas.linked_name(l.object, l.key)
$$;

-- As before, and the linked tables too: what is about their rows is put aside with them.
CREATE OR REPLACE FUNCTION schemas.is_archived(name text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT name LIKE 'm\_%' AND (
        EXISTS (SELECT FROM schemas.modules
                WHERE archived_at IS NOT NULL
                    AND key = substring(name FROM '^m_([a-z0-9_]+)[.:]'))
        OR EXISTS (SELECT FROM schemas.objects
                   WHERE archived_at IS NOT NULL
                       AND replace(name, ':', '.') = 'm_' || module || '.' || key)
        OR (name LIKE '%\_\_%' AND schemas.linked_archived_at(name) IS NOT NULL)
    )
$$;

CREATE OR REPLACE FUNCTION schemas.archived_at(name text) RETURNS timestamptz
LANGUAGE sql STABLE
AS $$
    SELECT CASE WHEN name LIKE 'm\_%' THEN coalesce(
        (SELECT archived_at FROM schemas.modules
         WHERE key = substring(name FROM '^m_([a-z0-9_]+)[.:]')),
        (SELECT archived_at FROM schemas.objects
         WHERE replace(name, ':', '.') = 'm_' || module || '.' || key),
        CASE WHEN name LIKE '%\_\_%' THEN schemas.linked_archived_at(name) END
    ) END
$$;
