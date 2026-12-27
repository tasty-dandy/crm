-- Tracked rows are identified by a single id.
ALTER TABLE accounts.account_extended_values
    ADD COLUMN id uuid NOT NULL DEFAULT gen_random_uuid(),
    DROP CONSTRAINT account_extended_values_pkey,
    ADD PRIMARY KEY (id),
    ADD UNIQUE (tenant_id, account_id, field_id);

-- Accounts used to choose their schema one by one. There is now a single one
-- for all the accounts of a tenant.
DO $$
DECLARE
    tenant uuid;
    used uuid[];
BEGIN
    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        SELECT array_agg(DISTINCT schema_id) INTO used
        FROM accounts.accounts WHERE schema_id IS NOT NULL;
        IF cardinality(used) > 1 THEN
            RAISE EXCEPTION 'the accounts of tenant % use several schemas (%): keep a single one before upgrading', tenant, used;
        END IF;
        UPDATE schemas.schemas SET target = 'accounts', archived_at = NULL WHERE id = used[1];
    END LOOP;
END
$$;
ALTER TABLE accounts.accounts DROP COLUMN schema_id;

SELECT kernel.track_table('accounts.accounts');
SELECT kernel.track_table('accounts.addresses', 'account_id');
SELECT kernel.track_table('accounts.account_extended_values', 'account_id');
