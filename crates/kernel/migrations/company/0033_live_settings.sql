-- Settings that change in the production too, at once: nothing in the database depends on
-- them. In a copy, they wait for a batch as the others, to be in the version that it makes.
CREATE FUNCTION kernel.refuse_locked_live_settings() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    refused boolean;
    updated boolean;
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        -- Whoever locks them waits for the changes in progress. Only a production keeps
        -- them locked.
        SELECT locked AND NOT kept, update_id IS NOT NULL INTO refused, updated
        FROM kernel.settings_lock FOR SHARE;
        IF updated THEN
            RAISE EXCEPTION 'the records wait' USING ERRCODE = 'CRM03';
        ELSIF refused THEN
            RAISE EXCEPTION 'the settings are locked' USING ERRCODE = 'CRM01';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- Instead of kernel.guard_settings, for a table told as `live`.
CREATE FUNCTION kernel.guard_live_settings(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TRIGGER refuse_locked BEFORE INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.refuse_locked_live_settings()', target);
END
$$;
