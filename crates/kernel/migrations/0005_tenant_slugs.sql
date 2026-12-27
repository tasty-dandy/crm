-- Short name of each tenant in the address of the CRM, such as /norelia. It is
-- public: the sign-in page finds the tenant with it.
-- Addresses the application uses, or may use, for itself.
CREATE FUNCTION kernel.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'aide', 'api', 'assets', 'compte', 'connexion', 'crm',
                    'health', 'invitation', 'login', 'static', 'support', 'www')
$$;

ALTER TABLE kernel.tenants
    ADD COLUMN slug text UNIQUE
        CONSTRAINT tenants_slug_format
            CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) BETWEEN 2 AND 40)
        CONSTRAINT tenants_slug_reserved CHECK (NOT kernel.is_reserved_slug(slug));

-- A free slug close to the name: "Café Œuvre & Fils" gives cafe-oeuvre-fils.
CREATE FUNCTION kernel.free_slug(name text) RETURNS text
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    base      text := replace(replace(lower(free_slug.name), 'œ', 'oe'), 'æ', 'ae');
    candidate text;
    suffix    int := 1;
BEGIN
    base := regexp_replace(normalize(base, NFD), '[\u0300-\u036f]', '', 'g');
    base := trim(BOTH '-' FROM regexp_replace(base, '[^a-z0-9]+', '-', 'g'));
    -- Leaves room for the suffix.
    base := rtrim(left(base, 32), '-');
    IF length(base) < 2 THEN
        base := 'entreprise';
    END IF;
    candidate := base;
    WHILE EXISTS (SELECT FROM kernel.tenants t WHERE t.slug = candidate)
        OR kernel.is_reserved_slug(candidate)
    LOOP
        suffix := suffix + 1;
        candidate := base || '-' || suffix;
    END LOOP;
    RETURN candidate;
END
$$;

DO $$
DECLARE
    tenant record;
BEGIN
    -- One at a time: each choice depends on the previous ones.
    FOR tenant IN SELECT id, name FROM kernel.tenants ORDER BY id LOOP
        UPDATE kernel.tenants SET slug = kernel.free_slug(tenant.name) WHERE id = tenant.id;
    END LOOP;
END
$$;

ALTER TABLE kernel.tenants ALTER COLUMN slug SET NOT NULL;
