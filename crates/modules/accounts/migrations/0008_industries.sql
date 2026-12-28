-- Industries: a tree that each tenant makes its own, in place of a free text.
CREATE TABLE accounts.industries (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    -- The one it is a part of.
    parent_id   uuid,
    labels      jsonb NOT NULL,
    -- Among those of the same parent.
    position    int NOT NULL,
    archived_at timestamptz,
    UNIQUE (tenant_id, id),
    FOREIGN KEY (tenant_id, parent_id) REFERENCES accounts.industries (tenant_id, id),
    CHECK (parent_id <> id)
);
CREATE INDEX industries_parent_idx ON accounts.industries (tenant_id, parent_id);
SELECT kernel.protect_table('accounts.industries');
SELECT kernel.track_table('accounts.industries');

ALTER TABLE accounts.accounts
    ADD COLUMN industry_id uuid,
    ADD FOREIGN KEY (tenant_id, industry_id) REFERENCES accounts.industries (tenant_id, id);
CREATE INDEX accounts_industry_idx ON accounts.accounts (tenant_id, industry_id);

-- The industry a text became. Can be found again from the past states, which
-- still hold the text.
CREATE FUNCTION accounts.former_industry(name text) RETURNS uuid
LANGUAGE sql STABLE
AS $$
    SELECT md5(kernel.current_tenant()::text || ':' || schemas.plain_label(name))::uuid
$$;

-- Each text already typed becomes an industry of the first level. Several
-- spellings of the same one, "Hôtel" and "hotel", become the most used.
DO $$
DECLARE
    tenant record;
BEGIN
    FOR tenant IN SELECT id, split_part(culture, '-', 1) AS language FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant.id);
        INSERT INTO accounts.industries (id, labels, position)
        SELECT accounts.former_industry(name), jsonb_build_object(tenant.language, name),
               row_number() OVER (ORDER BY schemas.plain_label(name)) - 1
        FROM (
            SELECT DISTINCT ON (schemas.plain_label(industry)) industry AS name
            FROM accounts.accounts WHERE industry IS NOT NULL
            GROUP BY industry
            ORDER BY schemas.plain_label(industry), count(*) DESC, industry
        ) used;
        -- Not a change made to the accounts: no event tells it.
        UPDATE accounts.accounts
        SET industry_id = accounts.former_industry(industry), industry = NULL
        WHERE industry IS NOT NULL;
    END LOOP;
END
$$;
ALTER TABLE accounts.accounts DROP COLUMN industry;
