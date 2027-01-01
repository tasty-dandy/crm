-- What the scripts of a tenant say of a message: its warnings, and the reason of an error.
-- Both can repeat what the message holds.
ALTER TABLE kernel.incoming
    ADD warnings jsonb,
    ADD CHECK (warnings IS NULL OR content IS NOT NULL);
CREATE INDEX incoming_warned_idx ON kernel.incoming (event_id)
    WHERE warnings IS NOT NULL AND processed_at IS NOT NULL;

-- They go with the content, whoever erases it. What kind of error it was stays.
CREATE FUNCTION kernel.forget_words() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.warnings := NULL;
    NEW.error := NEW.error #- '{failure,message}';
    RETURN NEW;
END $$;
CREATE TRIGGER forget_words BEFORE UPDATE ON kernel.incoming
    FOR EACH ROW WHEN (NEW.content IS NULL) EXECUTE FUNCTION kernel.forget_words();
