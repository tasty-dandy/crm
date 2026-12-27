-- Settings of the whole CRM, in a single row.
CREATE TABLE kernel.site (
    only_row       boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    -- Public: tells this CRM from another one when checking an address.
    id             uuid NOT NULL DEFAULT gen_random_uuid(),
    -- Each tenant is at <slug>.<host>. While NULL, tenants are at /<slug>.
    host           text,
    -- Names under the host that belong to other sites.
    reserved_names text[] NOT NULL DEFAULT '{}'
);
INSERT INTO kernel.site DEFAULT VALUES;

-- Changes of name and address are tracked like the rest.
ALTER TABLE kernel.tenants ADD COLUMN tenant_id uuid GENERATED ALWAYS AS (id) STORED;
SELECT kernel.track_table('kernel.tenants');

-- Links to a former address lead to the current one: nobody else may take it.
CREATE TABLE kernel.former_slugs (
    slug      text PRIMARY KEY,
    tenant_id uuid NOT NULL REFERENCES kernel.tenants (id)
);

CREATE OR REPLACE FUNCTION kernel.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'compte', 'connexion',
                    'crm', 'health', 'invitation', 'login', 'relais', 'static', 'support', 'www')
$$;

-- Refusals bear the names of the matching constraints of the table.
CREATE FUNCTION kernel.claim_slug() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.slug = OLD.slug THEN
        RETURN NEW;
    END IF;
    IF EXISTS (SELECT FROM kernel.site WHERE NEW.slug = ANY (reserved_names)) THEN
        RAISE check_violation USING CONSTRAINT = 'tenants_slug_reserved';
    END IF;
    IF EXISTS (SELECT FROM kernel.former_slugs f
               WHERE f.slug = NEW.slug AND f.tenant_id <> NEW.id) THEN
        RAISE unique_violation USING CONSTRAINT = 'tenants_slug_key';
    END IF;
    IF TG_OP = 'UPDATE' THEN
        DELETE FROM kernel.former_slugs f WHERE f.slug = NEW.slug;
        INSERT INTO kernel.former_slugs (slug, tenant_id) VALUES (OLD.slug, OLD.id);
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER claim_slug BEFORE INSERT OR UPDATE OF slug ON kernel.tenants
    FOR EACH ROW EXECUTE FUNCTION kernel.claim_slug();

CREATE OR REPLACE FUNCTION kernel.free_slug(name text) RETURNS text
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
    WHILE kernel.is_reserved_slug(candidate)
        OR EXISTS (SELECT FROM kernel.tenants t WHERE t.slug = candidate)
        OR EXISTS (SELECT FROM kernel.former_slugs f WHERE f.slug = candidate)
        OR EXISTS (SELECT FROM kernel.site s WHERE candidate = ANY (s.reserved_names))
    LOOP
        suffix := suffix + 1;
        candidate := base || '-' || suffix;
    END LOOP;
    RETURN candidate;
END
$$;

-- A browser keeps one session per address. Those opened from one another
-- share a group, and end together.
ALTER TABLE kernel.sessions ADD COLUMN group_id uuid NOT NULL DEFAULT gen_random_uuid();
CREATE INDEX sessions_group_idx ON kernel.sessions (group_id);

-- Sessions on their way from one address of the CRM to another.
CREATE TABLE kernel.handoffs (
    code_hash  text PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES kernel.sessions (id) ON DELETE CASCADE,
    -- Hash of a secret kept by the page that asked: nobody else can finish.
    challenge  text NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX handoffs_session_idx ON kernel.handoffs (session_id);
