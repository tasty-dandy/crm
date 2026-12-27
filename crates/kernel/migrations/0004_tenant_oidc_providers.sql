-- External sign-in providers now belong to a tenant, which manages its own.
-- What a provider asserts is only trusted for the tenant that declared it.
DROP TABLE kernel.oidc_flows;
DROP TABLE kernel.user_identities;
-- Sessions opened by the former providers had no tenant: start afresh.
DELETE FROM kernel.sessions;

CREATE TABLE kernel.oidc_providers (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    name       text NOT NULL,
    -- Never changes: identities are only meaningful for their issuer.
    issuer     text NOT NULL,
    client_id  text NOT NULL,
    active     boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, id),
    UNIQUE (tenant_id, name)
);
SELECT kernel.protect_table('kernel.oidc_providers');
SELECT kernel.track_table('kernel.oidc_providers');

-- Encrypted, and apart so that former secrets are not kept in the history.
CREATE TABLE kernel.oidc_provider_secrets (
    provider_id   uuid PRIMARY KEY,
    tenant_id     uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    client_secret bytea NOT NULL,
    FOREIGN KEY (tenant_id, provider_id) REFERENCES kernel.oidc_providers (tenant_id, id)
);
SELECT kernel.protect_table('kernel.oidc_provider_secrets');

-- The subject identifies a person at a provider.
CREATE TABLE kernel.user_identities (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    provider_id uuid NOT NULL,
    user_id     uuid NOT NULL REFERENCES kernel.users (id),
    subject     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (provider_id, subject),
    FOREIGN KEY (tenant_id, provider_id) REFERENCES kernel.oidc_providers (tenant_id, id)
);
CREATE INDEX user_identities_user_idx ON kernel.user_identities (tenant_id, user_id);
SELECT kernel.protect_table('kernel.user_identities');
SELECT kernel.track_table('kernel.user_identities', 'user_id');

-- A session opened by a provider only gives access to its tenant. One opened
-- by a password (both columns NULL) gives access to all those of the person.
ALTER TABLE kernel.sessions
    ADD COLUMN tenant_id uuid,
    ADD COLUMN provider_id uuid,
    ADD CHECK ((tenant_id IS NULL) = (provider_id IS NULL)),
    ADD FOREIGN KEY (tenant_id, provider_id) REFERENCES kernel.oidc_providers (tenant_id, id);
CREATE INDEX sessions_provider_idx ON kernel.sessions (provider_id);

-- Sign-ins in progress at an external provider.
CREATE TABLE kernel.oidc_flows (
    state_hash      text PRIMARY KEY,
    -- Secret kept by the browser that started: nobody else can finish.
    flow_hash       text NOT NULL,
    tenant_id       uuid NOT NULL,
    provider_id     uuid NOT NULL,
    nonce           text NOT NULL,
    pkce_verifier   text NOT NULL,
    invitation_hash text,
    link_user_id    uuid REFERENCES kernel.users (id),
    expires_at      timestamptz NOT NULL,
    FOREIGN KEY (tenant_id, provider_id) REFERENCES kernel.oidc_providers (tenant_id, id)
);
