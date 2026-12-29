-- The journal of a tenant tells what is here with what is in its own database.
CREATE INDEX events_time_idx ON system.events (tenant_id, occurred_at, id);
CREATE INDEX events_kind_idx ON system.events (tenant_id, kind, occurred_at, id);
CREATE INDEX events_actor_idx ON system.events (tenant_id, actor, occurred_at, id);

-- Same as kernel.changes. Only tells what is the current tenant's.
CREATE FUNCTION system.changes(operations uuid[])
RETURNS TABLE (tracking_id bigint, operation_id uuid, table_name text, row_id uuid,
               action text, before jsonb, after jsonb)
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    source text;
BEGIN
    FOR source IN
        SELECT DISTINCT t.table_name FROM system.tracking t
        WHERE t.tenant_id = system.current_tenant() AND t.operation_id = ANY (operations)
    LOOP
        RETURN QUERY EXECUTE format(
            'SELECT t.id, t.operation_id, t.table_name, t.row_id, t.action,
                    (SELECT p.data FROM %1$s p
                     WHERE p.tenant_id = h.tenant_id AND p.row_id = h.row_id
                         AND p.tracking_id < h.tracking_id
                     ORDER BY p.tracking_id DESC LIMIT 1),
                    CASE WHEN t.action <> ''delete'' THEN h.data END
             FROM system.tracking t JOIN %1$s h ON h.tracking_id = t.id
             WHERE t.tenant_id = system.current_tenant() AND h.tenant_id = t.tenant_id
                 AND t.operation_id = ANY ($1) AND t.table_name = $2',
            (source || '_history')::regclass
        ) USING operations, source;
    END LOOP;
END
$$;
