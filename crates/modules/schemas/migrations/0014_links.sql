-- A field of an object of the tenant, or of a table linked to one, can lead to a
-- record of another object. The records hold its id. No foreign key tells it: a
-- copy leaves out any row that one leads to nowhere from, and the records that
-- come with a module are not copied. Nothing deletes a record.
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_type_check,
    ADD CONSTRAINT fields_type_check
        CHECK (type IN ('text', 'number', 'boolean', 'date', 'list', 'link', 'object')),
    -- Name of the object in the schemas: « accounts », or « m_sales.deal ».
    -- Never changes.
    ADD COLUMN target text,
    ADD CONSTRAINT fields_target_check CHECK ((type = 'link') = (target IS NOT NULL)),
    ADD CONSTRAINT fields_link_check CHECK (type <> 'link' OR NOT multiple);
