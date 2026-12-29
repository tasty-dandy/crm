ALTER TABLE kernel.members ALTER CONSTRAINT members_role_id_fkey DEFERRABLE;
-- Several names can be exchanged at once.
ALTER TABLE kernel.roles DROP CONSTRAINT roles_name_key,
    ADD CONSTRAINT roles_name_key UNIQUE (name) DEFERRABLE;

-- The files of the versions of the settings call these two, and nothing else
-- of the kernel: they are kept for ever, and must go on working.

CREATE FUNCTION kernel.start_version(name text) RETURNS void
LANGUAGE sql
AS $$
    -- What goes and what replaces it are not checked until the end.
    SET CONSTRAINTS ALL DEFERRED;
    SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
           set_config('app.actor', COALESCE(kernel.current_actor(), 'system:settings'), true),
           -- Rather fail than keep everyone waiting.
           set_config('lock_timeout', '3s', true);
$$;

CREATE FUNCTION kernel.finish_version(name text) RETURNS void
LANGUAGE sql
AS $$
    LOCK TABLE kernel.events IN SHARE ROW EXCLUSIVE MODE;
    INSERT INTO kernel.events (actor, kind, entity_id, version, tracking_id)
    SELECT kernel.current_actor(), 'settings.applied', s.id, 1,
           (SELECT last_value FROM kernel.tracking_id_seq)
    FROM kernel.settings s
    WHERE EXISTS (SELECT FROM kernel.tracking t
                  WHERE t.operation_id = kernel.current_operation());
$$;
