-- A module of the tenant, or one of its objects or linked tables alone, can be
-- put aside when it goes away: its settings and its records stay here as they
-- are, and nobody sees them. What is in a module goes with it, without a mark of
-- its own.
ALTER TABLE schemas.modules
    ADD COLUMN archived_at timestamptz,
    -- Who did it, as in the events.
    ADD COLUMN archived_by text,
    -- How many records and rows there were then: a copy does not read them.
    ADD COLUMN held jsonb,
    ADD CONSTRAINT modules_held_check CHECK ((archived_at IS NULL) = (held IS NULL));
ALTER TABLE schemas.objects
    ADD COLUMN archived_at timestamptz,
    ADD COLUMN archived_by text,
    ADD COLUMN held jsonb,
    ADD CONSTRAINT objects_held_check CHECK ((archived_at IS NULL) = (held IS NULL));
ALTER TABLE schemas.linked_tables
    ADD COLUMN archived_at timestamptz,
    ADD COLUMN archived_by text,
    ADD COLUMN held jsonb,
    ADD CONSTRAINT linked_tables_held_check CHECK ((archived_at IS NULL) = (held IS NULL));

-- Whether a type of record, a table or a screen is in something put aside:
-- « m_sales:deal », « m_sales.deal », « m_sales:page:home ». The settings about
-- it are left out of all that people choose from.
CREATE FUNCTION schemas.is_archived(name text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT name LIKE 'm\_%' AND (
        EXISTS (SELECT FROM schemas.modules
                WHERE archived_at IS NOT NULL
                    AND key = substring(name FROM '^m_([a-z0-9_]+)[.:]'))
        OR EXISTS (SELECT FROM schemas.objects
                   WHERE archived_at IS NOT NULL
                       AND replace(name, ':', '.') = 'm_' || module || '.' || key)
    )
$$;
