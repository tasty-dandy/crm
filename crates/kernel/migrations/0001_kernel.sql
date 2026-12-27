CREATE TABLE kernel.tenants (
    id         uuid PRIMARY KEY,
    name       text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Read before the tenant is known, hence no row-level security here.
-- Only the kernel accesses this table.
CREATE TABLE kernel.api_tokens (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL REFERENCES kernel.tenants (id),
    label      text NOT NULL,
    token_hash text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz
);

-- Tenant of the current transaction, NULL when none was set.
CREATE FUNCTION kernel.current_tenant() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.tenant_id', true), '')::uuid $$;

-- Every module calls this for each of its tables: rows of other tenants
-- become invisible and unwritable, even if a query forgets to filter.
CREATE FUNCTION kernel.protect_table(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', target);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', target);
    EXECUTE format(
        'CREATE POLICY tenant_isolation ON %s
            USING (tenant_id = kernel.current_tenant())
            WITH CHECK (tenant_id = kernel.current_tenant())',
        target
    );
END
$$;

-- Journal of business facts, written in the same transaction as the change.
CREATE TABLE kernel.events (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    occurred_at timestamptz NOT NULL DEFAULT now(),
    actor       text NOT NULL,
    kind        text NOT NULL,
    entity_id   uuid NOT NULL,
    payload     jsonb NOT NULL
);
CREATE INDEX events_entity_idx ON kernel.events (tenant_id, entity_id, id);
SELECT kernel.protect_table('kernel.events');
