-- A specialization can have rights of its own: to see it, and to change it. Without them, it
-- follows those of the record.
ALTER TABLE schemas.linked_tables
    ADD COLUMN own_rights boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT linked_tables_own_rights_check
        CHECK (NOT own_rights OR kind = 'specialization');
