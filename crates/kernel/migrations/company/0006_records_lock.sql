-- The settings of a copy are changed in batches: from when one is opened until
-- it is closed, its records cannot be. NULL when none is open.
ALTER TABLE kernel.settings_lock
    ADD batch uuid,
    ADD CHECK (batch IS NULL OR NOT locked);

CREATE FUNCTION kernel.refuse_locked_records() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF kernel.current_actor() IS DISTINCT FROM 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = ''
       -- Without waiting for anyone: this is read for each record.
       AND EXISTS (SELECT FROM kernel.settings_lock WHERE batch IS NOT NULL) THEN
        RAISE EXCEPTION 'the records are locked' USING ERRCODE = 'CRM02';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- Every module calls this for each of its tables of records.
CREATE FUNCTION kernel.guard_records(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TRIGGER refuse_locked BEFORE INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.refuse_locked_records()', target);
END
$$;
