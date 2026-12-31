-- What the record that a link leads to has to meet: keys of guards about it. No
-- foreign key tells it, as the guards are in a module above this one.
ALTER TABLE schemas.fields
    -- Checked each time the record that has the link is saved.
    ADD COLUMN guard text,
    -- Only for the records that a search offers. Refuses nothing.
    ADD COLUMN search_guard text,
    ADD CONSTRAINT fields_guards_check
        CHECK (type = 'link' OR (guard IS NULL AND search_guard IS NULL));
