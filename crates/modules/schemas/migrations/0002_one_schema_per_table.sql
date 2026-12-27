SELECT kernel.track_table('schemas.schemas');
SELECT kernel.track_table('schemas.fields', 'schema_id');

-- Type of record this schema extends, e.g. "accounts": one per tenant. NULL
-- for a schema that only describes a structure nested in others.
ALTER TABLE schemas.schemas ADD COLUMN target text, ADD UNIQUE (tenant_id, target);
