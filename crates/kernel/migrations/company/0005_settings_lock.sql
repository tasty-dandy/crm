-- The settings of a tenant that has copies are only changed there, then applied
-- to it as a version. The database refuses the rest, whatever the way.
CREATE TABLE kernel.settings_lock (
    only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    locked   boolean NOT NULL DEFAULT false,
    -- A copy was opened once: they stay locked, even after it is deleted.
    kept     boolean NOT NULL DEFAULT false,
    CHECK (locked OR NOT kept)
);
INSERT INTO kernel.settings_lock DEFAULT VALUES;

CREATE FUNCTION kernel.refuse_locked_settings() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    refused boolean;
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        -- Whoever locks them waits for the changes in progress.
        SELECT locked INTO refused FROM kernel.settings_lock FOR SHARE;
        IF refused THEN
            RAISE EXCEPTION 'the settings are locked' USING ERRCODE = 'CRM01';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- Every module calls this for each of its tables of settings.
CREATE FUNCTION kernel.guard_settings(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TRIGGER refuse_locked BEFORE INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.refuse_locked_settings()', target);
END
$$;
SELECT kernel.guard_settings('kernel.settings');
SELECT kernel.guard_settings('kernel.roles');

-- The same, and tells that a version is being applied.
CREATE OR REPLACE FUNCTION kernel.start_version(name text) RETURNS void
LANGUAGE sql
AS $$
    -- What goes and what replaces it are not checked until the end.
    SET CONSTRAINTS ALL DEFERRED;
    SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
           set_config('app.actor', COALESCE(kernel.current_actor(), 'system:settings'), true),
           set_config('app.settings_version', name, true),
           -- Rather fail than keep everyone waiting.
           set_config('lock_timeout', '3s', true);
$$;
