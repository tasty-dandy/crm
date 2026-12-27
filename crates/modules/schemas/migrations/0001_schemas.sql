CREATE TABLE schemas.schemas (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    name        text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (tenant_id, id)
);
SELECT kernel.protect_table('schemas.schemas');

-- Fields are archived, never deleted: stored values keep a meaning.
CREATE TABLE schemas.fields (
    id               uuid PRIMARY KEY,
    tenant_id        uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    schema_id        uuid NOT NULL,
    key              text NOT NULL,
    label            text NOT NULL,
    type             text NOT NULL
        CHECK (type IN ('text', 'number', 'boolean', 'date', 'choice', 'object')),
    multiple         boolean NOT NULL,
    required         boolean NOT NULL,
    options          text[] NOT NULL,
    nested_schema_id uuid,
    position         int NOT NULL,
    archived_at      timestamptz,
    UNIQUE (tenant_id, id),
    UNIQUE (tenant_id, schema_id, key),
    FOREIGN KEY (tenant_id, schema_id) REFERENCES schemas.schemas (tenant_id, id),
    FOREIGN KEY (tenant_id, nested_schema_id) REFERENCES schemas.schemas (tenant_id, id),
    CHECK ((type = 'object') = (nested_schema_id IS NOT NULL)),
    CHECK ((type = 'choice') = (cardinality(options) > 0))
);
SELECT kernel.protect_table('schemas.fields');
