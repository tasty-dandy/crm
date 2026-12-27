-- People are called, not companies: phone numbers belong to the contacts.
-- Those already typed are first emptied one account at a time: its history
-- shows the number, and does not hold the next person to edit it responsible.
DO $$
DECLARE
    tenant uuid;
    account uuid;
BEGIN
    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        FOR account IN SELECT id FROM accounts.accounts WHERE phone IS NOT NULL LOOP
            -- An operation of its own.
            PERFORM kernel.migrate_as_tenant(tenant);
            UPDATE accounts.accounts SET phone = NULL WHERE id = account;
            INSERT INTO kernel.events (actor, kind, entity_id)
            VALUES (kernel.current_actor(), 'account.updated', account);
        END LOOP;
    END LOOP;
END
$$;
ALTER TABLE accounts.accounts DROP COLUMN phone;
