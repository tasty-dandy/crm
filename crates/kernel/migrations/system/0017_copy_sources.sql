-- The tenant that a copy was made from: its production, or another copy.
ALTER TABLE system.tenants ADD source_id uuid REFERENCES system.tenants (id);
CREATE INDEX tenants_source_idx ON system.tenants (source_id);
-- Two copies of the same tenant are told apart by their names.
CREATE UNIQUE INDEX tenants_copy_name_key ON system.tenants (production_id, lower(name))
    WHERE production_id IS NOT NULL;
