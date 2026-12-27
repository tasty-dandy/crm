-- People. One account per person, whatever the number of tenants they work
-- with: these tables belong to no tenant, and only the kernel reads them.
CREATE TABLE kernel.users (
    id            uuid PRIMARY KEY,
    email         text NOT NULL UNIQUE CHECK (email = lower(email)),
    name          text NOT NULL,
    -- NULL for someone who only signs in with an external provider.
    password_hash text,
    created_at    timestamptz NOT NULL DEFAULT now()
);

-- Accounts at external OpenID Connect providers. The subject identifies the
-- person; their e-mail address is never used for that.
CREATE TABLE kernel.user_identities (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES kernel.users (id),
    issuer     text NOT NULL,
    subject    text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (issuer, subject)
);
CREATE INDEX user_identities_user_idx ON kernel.user_identities (user_id);

CREATE TABLE kernel.sessions (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES kernel.users (id),
    token_hash text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_user_idx ON kernel.sessions (user_id);

-- Failed passwords, by e-mail address whether it exists or not.
CREATE TABLE kernel.login_failures (
    email      text PRIMARY KEY,
    failures   int NOT NULL,
    started_at timestamptz NOT NULL DEFAULT now()
);

-- Sign-ins in progress at an external provider.
CREATE TABLE kernel.oidc_flows (
    state_hash      text PRIMARY KEY,
    -- Secret kept by the browser that started: nobody else can finish.
    flow_hash       text NOT NULL,
    provider        text NOT NULL,
    nonce           text NOT NULL,
    pkce_verifier   text NOT NULL,
    invitation_hash text,
    link_user_id    uuid REFERENCES kernel.users (id),
    expires_at      timestamptz NOT NULL
);

-- Some rows must be found before the tenant is known: those matching a secret
-- presented by the caller, and the memberships of the person signing in.
CREATE FUNCTION kernel.presented_secret() RETURNS text
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.presented_secret', true), '') $$;

CREATE FUNCTION kernel.signed_in_user() RETURNS uuid
LANGUAGE sql STABLE
AS $$ SELECT NULLIF(current_setting('app.signed_in_user', true), '')::uuid $$;

CREATE TABLE kernel.roles (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    name        text NOT NULL,
    -- Everything is allowed, including managing users.
    is_admin    boolean NOT NULL DEFAULT false,
    permissions text[] NOT NULL DEFAULT '{}',
    UNIQUE (tenant_id, id),
    UNIQUE (tenant_id, name)
);
SELECT kernel.protect_table('kernel.roles');
SELECT kernel.track_table('kernel.roles');

-- Access of a person to a tenant.
CREATE TABLE kernel.memberships (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    user_id    uuid NOT NULL REFERENCES kernel.users (id),
    role_id    uuid NOT NULL,
    active     boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, user_id),
    FOREIGN KEY (tenant_id, role_id) REFERENCES kernel.roles (tenant_id, id)
);
CREATE INDEX memberships_user_idx ON kernel.memberships (user_id);
SELECT kernel.protect_table('kernel.memberships');
CREATE POLICY own_memberships ON kernel.memberships
    FOR SELECT USING (user_id = kernel.signed_in_user());
SELECT kernel.track_table('kernel.memberships', 'user_id');

CREATE TABLE kernel.invitations (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    email       text NOT NULL,
    role_id     uuid NOT NULL,
    token_hash  text NOT NULL UNIQUE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    accepted_at timestamptz,
    revoked_at  timestamptz,
    FOREIGN KEY (tenant_id, role_id) REFERENCES kernel.roles (tenant_id, id)
);
SELECT kernel.protect_table('kernel.invitations');
CREATE POLICY presented_invitation ON kernel.invitations
    FOR SELECT USING (token_hash = kernel.presented_secret());
SELECT kernel.track_table('kernel.invitations');

SELECT kernel.protect_table('kernel.api_tokens');
CREATE POLICY presented_token ON kernel.api_tokens
    FOR SELECT USING (token_hash = kernel.presented_secret());
SELECT kernel.track_table('kernel.api_tokens');

DO $$
DECLARE
    tenant uuid;
BEGIN
    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        INSERT INTO kernel.roles (id, name, is_admin)
        VALUES (gen_random_uuid(), 'Administrateur', true);
    END LOOP;
END
$$;
