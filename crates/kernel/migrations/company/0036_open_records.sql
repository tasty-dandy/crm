-- The records of a copy change while its settings do: whoever changes the settings tries them
-- at once. The records only wait while a version of the settings is being applied.
CREATE OR REPLACE FUNCTION kernel.refuse_locked_records() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    updated boolean;
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        -- Without waiting for anyone: this is read for each record.
        SELECT update_id IS NOT NULL INTO updated FROM kernel.settings_lock;
        IF updated THEN
            RAISE EXCEPTION 'the records wait' USING ERRCODE = 'CRM03';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;
