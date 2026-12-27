-- Languages and customs that a tenant opens to its members, among those of the
-- program. The names it gives to things always exist in that of reference.
ALTER TABLE kernel.tenants
    ADD COLUMN cultures text[] NOT NULL DEFAULT '{fr-FR}',
    ADD COLUMN culture  text   NOT NULL DEFAULT 'fr-FR',
    ADD CONSTRAINT tenants_culture_open CHECK (culture = ANY (cultures));

-- Chosen by the person, tenant by tenant. NULL follows their browser. Kept
-- when the tenant closes it, in case it opens again.
ALTER TABLE kernel.memberships ADD COLUMN culture text;
