-- Each event about a record tells which one came just before it, about the same
-- record: from any of them, one can go back to the first.
ALTER TABLE kernel.events
    -- None for the first one. None either for those recorded before this column:
    -- events_entity_idx finds it.
    ADD COLUMN previous_id uuid;

-- Whoever records an event holds its record until the end of the transaction (see
-- lock_object and record_all in the program): the last one is the right one. Each row
-- of a same INSERT sees those before it.
CREATE FUNCTION kernel.follow_previous() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    SELECT e.uid INTO NEW.previous_id FROM kernel.events e
    WHERE e.entity_id = NEW.entity_id ORDER BY e.id DESC LIMIT 1;
    RETURN NEW;
END
$$;
CREATE TRIGGER follow_previous BEFORE INSERT ON kernel.events
    FOR EACH ROW WHEN (NEW.entity_id IS NOT NULL) EXECUTE FUNCTION kernel.follow_previous();
