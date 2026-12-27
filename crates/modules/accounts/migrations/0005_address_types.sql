-- What addresses are used for: each tenant has a list of its own, which its
-- administrators change.
CREATE TABLE accounts.address_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    -- Kept by the addresses, and by their history. Never changes.
    key         text NOT NULL,
    label       text NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz,
    UNIQUE (tenant_id, key)
);
SELECT kernel.protect_table('accounts.address_types');
SELECT kernel.track_table('accounts.address_types');

-- The list every tenant starts with.
CREATE FUNCTION accounts.add_first_address_types(tenant uuid) RETURNS void
LANGUAGE sql
AS $$
    INSERT INTO accounts.address_types (tenant_id, key, label, position)
    VALUES (tenant, 'billing', 'Facturation', 0),
           (tenant, 'shipping', 'Livraison', 1),
           (tenant, 'other', 'Autre', 2);
$$;

CREATE FUNCTION accounts.prepare_tenant() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM accounts.add_first_address_types(NEW.id);
    RETURN NULL;
END
$$;
CREATE TRIGGER prepare_accounts AFTER INSERT ON kernel.tenants
    FOR EACH ROW EXECUTE FUNCTION accounts.prepare_tenant();

DO $$
DECLARE
    tenant uuid;
BEGIN
    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        PERFORM accounts.add_first_address_types(tenant);
    END LOOP;
END
$$;

ALTER TABLE accounts.addresses
    DROP CONSTRAINT addresses_kind_check,
    ADD FOREIGN KEY (tenant_id, kind) REFERENCES accounts.address_types (tenant_id, key);
CREATE INDEX addresses_kind_idx ON accounts.addresses (tenant_id, kind);
