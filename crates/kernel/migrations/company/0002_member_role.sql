-- The role that every tenant has besides that of the administrators: it works
-- on all the records, and changes no setting. The program names it. Each module
-- adds its own permissions, in its migrations.
ALTER TABLE kernel.roles ADD COLUMN is_default boolean NOT NULL DEFAULT false;
CREATE UNIQUE INDEX roles_default_idx ON kernel.roles (is_default) WHERE is_default;

-- The name may already be that of a role made by the tenant.
INSERT INTO kernel.roles (id, name, is_default)
SELECT gen_random_uuid(),
       CASE WHEN EXISTS (SELECT FROM kernel.roles WHERE name = 'Membre')
            THEN 'Membre (CRM)' ELSE 'Membre' END,
       true;
