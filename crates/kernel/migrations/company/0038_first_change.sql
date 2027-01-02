-- Nobody says any more that they start to change the settings of a copy: the first change does,
-- in the same transaction. The program writes it in the system database before it is saved, or
-- refuses the change: see `environments::batches::opens`.

-- To call before a change of the settings. Whether they can change, or will once it is saved.
CREATE FUNCTION kernel.enter_settings() RETURNS boolean
LANGUAGE plpgsql
AS $$
DECLARE
    found kernel.settings_lock;
BEGIN
    SELECT * INTO found FROM kernel.settings_lock;
    -- Only a production keeps them locked, and nobody waits for what the program does alone.
    IF found.locked AND NOT found.kept AND found.update_id IS NULL
       AND COALESCE(kernel.current_actor(), 'system') NOT LIKE 'system%' THEN
        -- The others wait for the first one, then go on with what it opened.
        SELECT * INTO found FROM kernel.settings_lock FOR UPDATE;
        IF found.locked AND NOT found.kept AND found.update_id IS NULL THEN
            UPDATE kernel.settings_lock SET locked = false, batch = gen_random_uuid()
            RETURNING * INTO found;
            PERFORM set_config('app.opens_batch', 'true', true);
        END IF;
    ELSE
        -- Whoever locks them waits for the changes in progress.
        SELECT * INTO found FROM kernel.settings_lock FOR SHARE;
    END IF;
    IF found.batch IS NOT NULL THEN
        PERFORM set_config('app.changes_settings', 'true', true);
    END IF;
    RETURN NOT found.locked;
END
$$;

CREATE OR REPLACE FUNCTION kernel.refuse_locked_settings() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = ''
       AND NOT kernel.enter_settings() THEN
        RAISE EXCEPTION 'the settings are locked' USING ERRCODE = 'CRM01';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

CREATE OR REPLACE FUNCTION kernel.refuse_locked_live_settings() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    opened boolean;
    updated boolean;
    always boolean;
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        opened := kernel.enter_settings();
        SELECT update_id IS NOT NULL, kept INTO updated, always FROM kernel.settings_lock;
        IF updated THEN
            RAISE EXCEPTION 'the records wait' USING ERRCODE = 'CRM03';
        ELSIF NOT opened AND NOT always THEN
            RAISE EXCEPTION 'the settings are locked' USING ERRCODE = 'CRM01';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;
