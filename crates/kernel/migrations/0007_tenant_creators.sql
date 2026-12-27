-- Who may create tenants. It concerns the whole CRM, so no role of a tenant
-- can grant it: the person installing has it, or the command line gives it.
ALTER TABLE kernel.users ADD COLUMN can_create_tenants boolean NOT NULL DEFAULT false;
