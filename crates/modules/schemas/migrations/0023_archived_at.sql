-- When what it names was put aside, as `schemas.is_archived` tells whether it was. A module
-- takes all that is in it with it.
CREATE FUNCTION schemas.archived_at(name text) RETURNS timestamptz
LANGUAGE sql STABLE
AS $$
    SELECT CASE WHEN name LIKE 'm\_%' THEN coalesce(
        (SELECT archived_at FROM schemas.modules
         WHERE key = substring(name FROM '^m_([a-z0-9_]+)[.:]')),
        (SELECT archived_at FROM schemas.objects
         WHERE replace(name, ':', '.') = 'm_' || module || '.' || key)
    ) END
$$;
