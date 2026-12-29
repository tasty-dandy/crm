-- A version of the settings removes and adds rows before all of them agree.
ALTER TABLE schemas.fields
    ALTER CONSTRAINT fields_schema_id_fkey DEFERRABLE;
ALTER TABLE schemas.fields
    ALTER CONSTRAINT fields_nested_schema_id_fkey DEFERRABLE;
