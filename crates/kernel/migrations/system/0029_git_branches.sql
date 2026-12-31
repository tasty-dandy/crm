-- The branch of each environment in the git repository of its tenant: it is
-- always at the version that the environment has.
CREATE TABLE system.git_branches (
    environment_id uuid PRIMARY KEY REFERENCES system.tenants (id) ON DELETE CASCADE,
    -- The one that has the repository and the versions.
    production_id  uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    name           text NOT NULL,
    -- Where it was the last time that the CRM wrote there. NULL if it never did.
    version_id     uuid REFERENCES system.settings_versions (id)
);
-- Some services do not tell capitals apart.
CREATE UNIQUE INDEX git_branches_name_key ON system.git_branches (production_id, lower(name));

-- Until now, there was one for all of them.
INSERT INTO system.git_branches (environment_id, production_id, name)
SELECT t.id, t.id, 'crm' FROM system.tenants t
WHERE t.production_id IS NULL AND t.version_id IS NOT NULL;
INSERT INTO system.git_branches (environment_id, production_id, name)
SELECT t.id, t.production_id, CASE t.slug WHEN 'crm' THEN 'crm-copy' ELSE t.slug END
FROM system.tenants t
WHERE t.production_id IS NOT NULL;
