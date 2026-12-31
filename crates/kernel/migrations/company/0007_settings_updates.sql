-- A version of the settings is being put in production here: from before the
-- backup until the end, the records can only be read. NULL the rest of the time.
ALTER TABLE kernel.settings_lock ADD update_id uuid;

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
        ELSIF changed THEN
            RAISE EXCEPTION 'the records are locked' USING ERRCODE = 'CRM02';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- First in the file of an update: once someone has ended it, that file no
-- longer does anything, even if the program that applies it is still there.
-- Whoever ends it waits for the file.
CREATE FUNCTION kernel.continue_update(id uuid) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM FROM kernel.settings_lock WHERE update_id = id FOR SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'the update % is over', id;
    END IF;
END
$$;
