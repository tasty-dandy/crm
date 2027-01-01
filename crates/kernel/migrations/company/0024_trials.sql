-- What a setting would write can be tried while the settings are being changed: the
-- records are locked then, but nothing of a trial is ever saved. See `Db::begin_trial`,
-- the only one to say that it is one.
CREATE OR REPLACE FUNCTION kernel.refuse_locked_records() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    updated boolean;
    changed boolean;
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        -- Without waiting for anyone: this is read for each record.
        SELECT update_id IS NOT NULL, batch IS NOT NULL INTO updated, changed
        FROM kernel.settings_lock;
        IF updated THEN
            RAISE EXCEPTION 'the records wait' USING ERRCODE = 'CRM03';
        ELSIF changed AND COALESCE(current_setting('app.trial', true), '') = '' THEN
            RAISE EXCEPTION 'the records are locked' USING ERRCODE = 'CRM02';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;
