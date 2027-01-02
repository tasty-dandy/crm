-- What a file does not say of the records that it makes, by field: who is in charge of them,
-- the type of their addresses…
ALTER TABLE imports.imports
    ADD COLUMN fixed jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(fixed) = 'object');
-- What the file did to the rows that go with a record, an address or an e-mail, to undo it:
-- [{"of": "contacts.emails", "id": "…", "before": null}]. `before` has what the changed fields
-- had, and nothing for a row that was added. Kept and emptied as the other `before` is.
ALTER TABLE imports.rows ADD COLUMN parts jsonb;
