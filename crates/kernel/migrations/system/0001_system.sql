-- What is common to all tenants, or needed before opening the database of one:
-- the tenants themselves, people, and who may enter where.

-- Tenant of the current transaction, NULL when none was set.
CREATE FUNCTION system.current_tenant() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.tenant_id', true), '')::uuid $$;

CREATE FUNCTION system.current_operation() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.operation_id', true), '')::uuid $$;

CREATE FUNCTION system.current_actor() RETURNS text
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.actor', true), '') $$;

-- Some rows must be found before the tenant is known: those matching a secret
-- presented by the caller, and the accesses of the person signing in.
CREATE FUNCTION system.presented_secret() RETURNS text
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.presented_secret', true), '') $$;

CREATE FUNCTION system.signed_in_user() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.signed_in_user', true), '')::uuid $$;

-- For each table that belongs to a tenant: rows of the others become invisible
-- and unwritable, even if a query forgets to filter.
CREATE FUNCTION system.protect_table(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', target);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', target);
    EXECUTE format(
        'CREATE POLICY tenant_isolation ON %s
            USING (tenant_id = system.current_tenant())
            WITH CHECK (tenant_id = system.current_tenant())',
        target
    );
END
$$;

-- Every change to a table that belongs to a tenant leaves a trace, as in the
-- database of the tenant itself:
--   system.events      why: the business fact
--   system.tracking    what: which table, which row, which action
--   <table>_history    content: the row after the change
-- The three share the id of the operation (one transaction).
CREATE TABLE system.events (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- What tells an event from any other, for ever.
    uid          uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    -- No foreign key: the trace outlives a tenant whose creation failed.
    tenant_id    uuid NOT NULL DEFAULT system.current_tenant(),
    operation_id uuid NOT NULL DEFAULT system.current_operation(),
    occurred_at  timestamptz NOT NULL DEFAULT now(),
    actor        text NOT NULL DEFAULT system.current_actor(),
    kind         text NOT NULL,
    object_type  text NOT NULL GENERATED ALWAYS AS (split_part(kind, '.', 1)) STORED,
    version      int NOT NULL,
    entity_id    uuid NOT NULL
);
CREATE INDEX events_entity_idx ON system.events (tenant_id, entity_id, id);
CREATE INDEX events_operation_idx ON system.events (tenant_id, operation_id);

CREATE TABLE system.tracking (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id    uuid NOT NULL,
    operation_id uuid NOT NULL,
    occurred_at  timestamptz NOT NULL DEFAULT now(),
    actor        text NOT NULL,
    table_name   text NOT NULL,
    row_id       uuid NOT NULL,
    action       text NOT NULL CHECK (action IN ('insert', 'update', 'delete'))
);
CREATE INDEX tracking_operation_idx ON system.tracking (tenant_id, operation_id);
CREATE INDEX tracking_row_idx ON system.tracking (tenant_id, table_name, row_id, id);

CREATE FUNCTION system.track_change() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    source text := TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME;
    data jsonb;
    tracking_id bigint;
BEGIN
    -- An update that changes nothing is not a change.
    IF TG_OP = 'UPDATE' AND NEW IS NOT DISTINCT FROM OLD THEN
        RETURN NULL;
    END IF;
    data := to_jsonb(CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END);
    INSERT INTO system.tracking (tenant_id, operation_id, actor, table_name, row_id, action)
    VALUES ((data ->> 'tenant_id')::uuid, system.current_operation(), system.current_actor(),
            source, (data ->> 'id')::uuid, lower(TG_OP))
    RETURNING id INTO tracking_id;
    EXECUTE format(
        'INSERT INTO %s (tracking_id, tenant_id, row_id, data) VALUES ($1, $2, $3, $4)',
        (source || '_history')::regclass
    ) USING tracking_id, (data ->> 'tenant_id')::uuid, (data ->> 'id')::uuid, data;
    RETURN NULL;
END
$$;

CREATE FUNCTION system.refuse_change() RETURNS trigger
LANGUAGE plpgsql
AS $$ BEGIN RAISE EXCEPTION '% is append-only', TG_TABLE_NAME; END $$;

CREATE FUNCTION system.make_append_only(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TRIGGER append_only BEFORE UPDATE OR DELETE OR TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION system.refuse_change()', target);
END
$$;
SELECT system.protect_table('system.events');
SELECT system.protect_table('system.tracking');
SELECT system.make_append_only('system.events');
SELECT system.make_append_only('system.tracking');

-- For each table with the columns "id uuid" and "tenant_id uuid".
CREATE FUNCTION system.track_table(source text) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    EXECUTE format(
        'CREATE TABLE %s_history (
            tracking_id bigint PRIMARY KEY REFERENCES system.tracking (id),
            tenant_id   uuid NOT NULL,
            row_id      uuid NOT NULL,
            data        jsonb NOT NULL
        )', source);
    EXECUTE format('CREATE INDEX ON %s_history (tenant_id, row_id, tracking_id)', source);
    PERFORM system.protect_table((source || '_history')::regclass);
    PERFORM system.make_append_only((source || '_history')::regclass);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION system.track_change()', source);
    -- TRUNCATE would skip the trigger above.
    EXECUTE format(
        'CREATE TRIGGER refuse_truncate BEFORE TRUNCATE ON %s
            FOR EACH STATEMENT EXECUTE FUNCTION system.refuse_change()', source);
END
$$;

-- No change without an event: checked when the transaction ends, whatever the
-- way the rows were changed.
CREATE FUNCTION system.require_event() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM system.events e
                   WHERE e.tenant_id = NEW.tenant_id AND e.operation_id = NEW.operation_id) THEN
        RAISE EXCEPTION 'change of % without an event', NEW.table_name
            USING HINT = 'Call events::record_system in the same transaction.';
    END IF;
    RETURN NULL;
END
$$;
CREATE CONSTRAINT TRIGGER require_event AFTER INSERT ON system.tracking
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION system.require_event();

-- Settings of the whole CRM, in a single row.
CREATE TABLE system.site (
    only_row       boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    -- Public: tells this CRM from another one when checking an address.
    id             uuid NOT NULL DEFAULT gen_random_uuid(),
    -- Each tenant is at <slug>.<host>. While NULL, tenants are at /<slug>.
    host           text,
    -- Names under the host that belong to other sites.
    reserved_names text[] NOT NULL DEFAULT '{}'
);
INSERT INTO system.site DEFAULT VALUES;

-- PostgreSQL servers that hold the databases of the tenants.
CREATE TABLE system.servers (
    id   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL UNIQUE,
    -- NULL for the server of this very database, reached in the same way.
    host text,
    port int CHECK (port BETWEEN 1 AND 65535),
    CHECK ((host IS NULL) = (port IS NULL))
);
INSERT INTO system.servers (name) VALUES ('CRM');

-- Addresses that the application uses, or may use, for itself.
CREATE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'compte', 'connexion',
                    'crm', 'health', 'invitation', 'login', 'relais', 'static', 'support', 'www')
$$;

CREATE TABLE system.tenants (
    id            uuid PRIMARY KEY,
    tenant_id     uuid GENERATED ALWAYS AS (id) STORED,
    name          text NOT NULL,
    -- Its name in the address of the CRM, such as /norelia. It is public: the
    -- sign-in page finds the tenant with it.
    slug          text NOT NULL
        CONSTRAINT tenants_slug_key UNIQUE
        CONSTRAINT tenants_slug_format
            CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) BETWEEN 2 AND 40)
        CONSTRAINT tenants_slug_reserved CHECK (NOT system.is_reserved_slug(slug)),
    -- Where its database is. The only place that says it: the server can
    -- change, never the name of the database.
    server_id     uuid NOT NULL REFERENCES system.servers (id),
    database_name text NOT NULL CHECK (database_name ~ '^[a-z][a-z0-9_]{0,62}$'),
    -- Only an open tenant can be entered.
    state         text NOT NULL DEFAULT 'creating' CHECK (state IN ('creating', 'open')),
    created_at    timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT tenants_database_key UNIQUE (server_id, database_name)
);
SELECT system.track_table('system.tenants');

-- Links to a former address lead to the current one: nobody else may take it.
CREATE TABLE system.former_slugs (
    slug      text PRIMARY KEY,
    tenant_id uuid NOT NULL REFERENCES system.tenants (id)
);

-- Refusals bear the names of the matching constraints of the table.
CREATE FUNCTION system.claim_slug() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.slug = OLD.slug THEN
        RETURN NEW;
    END IF;
    IF EXISTS (SELECT FROM system.site WHERE NEW.slug = ANY (reserved_names)) THEN
        RAISE check_violation USING CONSTRAINT = 'tenants_slug_reserved';
    END IF;
    IF EXISTS (SELECT FROM system.former_slugs f
               WHERE f.slug = NEW.slug AND f.tenant_id <> NEW.id) THEN
        RAISE unique_violation USING CONSTRAINT = 'tenants_slug_key';
    END IF;
    IF TG_OP = 'UPDATE' THEN
        DELETE FROM system.former_slugs f WHERE f.slug = NEW.slug;
        INSERT INTO system.former_slugs (slug, tenant_id) VALUES (OLD.slug, OLD.id);
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER claim_slug BEFORE INSERT OR UPDATE OF slug ON system.tenants
    FOR EACH ROW EXECUTE FUNCTION system.claim_slug();

-- A plain name made of letters, digits and hyphens: "Café Œuvre & Fils" gives
-- cafe-oeuvre-fils. Short enough for a suffix.
CREATE FUNCTION system.plain_name(name text) RETURNS text
LANGUAGE plpgsql IMMUTABLE
AS $$
DECLARE
    plain text := replace(replace(lower(name), 'œ', 'oe'), 'æ', 'ae');
BEGIN
    plain := regexp_replace(normalize(plain, NFD), '[\u0300-\u036f]', '', 'g');
    plain := trim(BOTH '-' FROM regexp_replace(plain, '[^a-z0-9]+', '-', 'g'));
    plain := rtrim(left(plain, 32), '-');
    RETURN CASE WHEN length(plain) < 2 THEN 'entreprise' ELSE plain END;
END
$$;

-- A free slug close to the name.
CREATE FUNCTION system.free_slug(name text) RETURNS text
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    base      text := system.plain_name(free_slug.name);
    candidate text := base;
    suffix    int := 1;
BEGIN
    WHILE system.is_reserved_slug(candidate)
        OR EXISTS (SELECT FROM system.tenants t WHERE t.slug = candidate)
        OR EXISTS (SELECT FROM system.former_slugs f WHERE f.slug = candidate)
        OR EXISTS (SELECT FROM system.site s WHERE candidate = ANY (s.reserved_names))
    LOOP
        suffix := suffix + 1;
        candidate := base || '-' || suffix;
    END LOOP;
    RETURN candidate;
END
$$;

-- People. One account per person, whatever the number of tenants they work
-- with: these tables belong to no tenant.
CREATE TABLE system.users (
    id                 uuid PRIMARY KEY,
    email              text NOT NULL UNIQUE CHECK (email = lower(email)),
    -- Each tenant has a copy, in kernel.members.
    name               text NOT NULL,
    -- NULL for someone who only signs in with an external provider.
    password_hash      text,
    -- It concerns the whole CRM, so no role of a tenant can grant it.
    can_create_tenants boolean NOT NULL DEFAULT false,
    created_at         timestamptz NOT NULL DEFAULT now()
);

-- Failed passwords, by e-mail address whether it exists or not.
CREATE TABLE system.login_failures (
    email      text PRIMARY KEY,
    failures   int NOT NULL,
    started_at timestamptz NOT NULL DEFAULT now()
);

-- Who may enter a tenant. What they may do there is in its own database.
CREATE TABLE system.accesses (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    user_id    uuid NOT NULL REFERENCES system.users (id),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, user_id)
);
CREATE INDEX accesses_user_idx ON system.accesses (user_id);
SELECT system.protect_table('system.accesses');
CREATE POLICY own_accesses ON system.accesses
    FOR SELECT USING (user_id = system.signed_in_user());
SELECT system.track_table('system.accesses');

CREATE TABLE system.invitations (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    email       text NOT NULL,
    -- One of kernel.roles, in the database of the tenant.
    role_id     uuid NOT NULL,
    token_hash  text NOT NULL UNIQUE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    accepted_at timestamptz,
    revoked_at  timestamptz
);
SELECT system.protect_table('system.invitations');
CREATE POLICY presented_invitation ON system.invitations
    FOR SELECT USING (token_hash = system.presented_secret());
SELECT system.track_table('system.invitations');

CREATE TABLE system.api_tokens (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    label      text NOT NULL,
    token_hash text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz
);
SELECT system.protect_table('system.api_tokens');
CREATE POLICY presented_token ON system.api_tokens
    FOR SELECT USING (token_hash = system.presented_secret());
SELECT system.track_table('system.api_tokens');

-- External sign-in providers belong to a tenant, which manages its own. What a
-- provider asserts is only trusted for the tenant that declared it.
CREATE TABLE system.oidc_providers (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    name       text NOT NULL,
    -- Never changes: identities are only meaningful for their issuer.
    issuer     text NOT NULL,
    client_id  text NOT NULL,
    active     boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id),
    UNIQUE (tenant_id, name)
);
SELECT system.protect_table('system.oidc_providers');
SELECT system.track_table('system.oidc_providers');

-- Encrypted, and apart so that former secrets are not kept in the history.
CREATE TABLE system.oidc_provider_secrets (
    provider_id   uuid PRIMARY KEY,
    tenant_id     uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    client_secret bytea NOT NULL,
    FOREIGN KEY (tenant_id, provider_id) REFERENCES system.oidc_providers (tenant_id, id)
);
SELECT system.protect_table('system.oidc_provider_secrets');

-- The subject identifies a person at a provider; their e-mail address is never
-- used for that.
CREATE TABLE system.user_identities (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    provider_id uuid NOT NULL,
    user_id     uuid NOT NULL REFERENCES system.users (id),
    subject     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider_id, subject),
    FOREIGN KEY (tenant_id, provider_id) REFERENCES system.oidc_providers (tenant_id, id)
);
CREATE INDEX user_identities_user_idx ON system.user_identities (tenant_id, user_id);
SELECT system.protect_table('system.user_identities');
SELECT system.track_table('system.user_identities');

CREATE TABLE system.sessions (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES system.users (id),
    token_hash  text NOT NULL UNIQUE,
    -- A session opened by a provider only gives access to its tenant. One
    -- opened by a password (both columns NULL) gives access to all those of
    -- the person.
    tenant_id   uuid,
    provider_id uuid,
    -- A browser keeps one session per address. Those opened from one another
    -- share a group, and end together.
    group_id    uuid NOT NULL DEFAULT gen_random_uuid(),
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    CHECK ((tenant_id IS NULL) = (provider_id IS NULL)),
    FOREIGN KEY (tenant_id, provider_id) REFERENCES system.oidc_providers (tenant_id, id)
);
CREATE INDEX sessions_user_idx ON system.sessions (user_id);
CREATE INDEX sessions_provider_idx ON system.sessions (provider_id);
CREATE INDEX sessions_group_idx ON system.sessions (group_id);

-- Sessions on their way from one address of the CRM to another.
CREATE TABLE system.handoffs (
    code_hash  text PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES system.sessions (id) ON DELETE CASCADE,
    -- Hash of a secret kept by the page that asked: nobody else can finish.
    challenge  text NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX handoffs_session_idx ON system.handoffs (session_id);

-- Sign-ins in progress at an external provider.
CREATE TABLE system.oidc_flows (
    state_hash      text PRIMARY KEY,
    -- Secret kept by the browser that started: nobody else can finish.
    flow_hash       text NOT NULL,
    tenant_id       uuid NOT NULL,
    provider_id     uuid NOT NULL,
    nonce           text NOT NULL,
    pkce_verifier   text NOT NULL,
    invitation_hash text,
    link_user_id    uuid REFERENCES system.users (id),
    expires_at      timestamptz NOT NULL,
    FOREIGN KEY (tenant_id, provider_id) REFERENCES system.oidc_providers (tenant_id, id)
);
