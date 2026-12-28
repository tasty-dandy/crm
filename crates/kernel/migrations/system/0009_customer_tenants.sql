-- Tenants are created by customer accounts, within what they were given. This
-- right only tells who administers the CRM.
ALTER TABLE system.users RENAME can_create_tenants TO administers_crm;

-- Both NULL: without limit.
ALTER TABLE system.customer_resources
    ALTER tenants DROP NOT NULL,
    ALTER space_gb DROP NOT NULL,
    ADD CHECK ((tenants IS NULL) = (space_gb IS NULL));

-- The tenants made before join a customer account of the administrator, without
-- limit.
DO $$
DECLARE
    owner system.users;
    customer uuid;
    tenant uuid;
BEGIN
    SELECT * INTO owner FROM system.users WHERE administers_crm ORDER BY created_at, id LIMIT 1;
    IF owner.id IS NULL OR NOT EXISTS (SELECT FROM system.tenants WHERE customer_id IS NULL) THEN
        RETURN;
    END IF;
    SELECT customer_id INTO customer FROM system.customer_admins
    WHERE user_id = owner.id ORDER BY created_at LIMIT 1;
    IF customer IS NULL THEN
        customer := gen_random_uuid();
        INSERT INTO system.customers (id, name, created_by)
        VALUES (customer, owner.name, owner.id);
        INSERT INTO system.customer_admins (customer_id, user_id) VALUES (customer, owner.id);
    END IF;
    INSERT INTO system.customer_resources (customer_id, server_id)
    SELECT customer, id FROM system.servers WHERE host IS NULL
    ON CONFLICT (customer_id) DO UPDATE SET tenants = NULL, space_gb = NULL;

    -- Each change is checked at once: later, only the last tenant would be seen.
    SET CONSTRAINTS system.require_event IMMEDIATE;
    PERFORM set_config('app.actor', 'migration', true);
    FOR tenant IN SELECT id FROM system.tenants WHERE customer_id IS NULL LOOP
        PERFORM set_config('app.tenant_id', tenant::text, true),
                set_config('app.operation_id', gen_random_uuid()::text, true);
        INSERT INTO system.events (kind, version, entity_id)
        VALUES ('tenant.attached', 1, tenant);
        UPDATE system.tenants SET customer_id = customer WHERE id = tenant;
    END LOOP;
    PERFORM set_config('app.tenant_id', '', true), set_config('app.operation_id', '', true),
            set_config('app.actor', '', true);
    SET CONSTRAINTS system.require_event DEFERRED;
END
$$;
