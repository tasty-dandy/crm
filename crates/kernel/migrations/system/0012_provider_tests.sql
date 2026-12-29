-- A provider is tried by an administrator before everyone sees it.
ALTER TABLE system.oidc_providers ALTER active SET DEFAULT false;
-- Last successful test, with the settings it has now.
ALTER TABLE system.oidc_providers ADD tested_at timestamptz;

-- Who started a test: it opens no session, and links nobody.
ALTER TABLE system.oidc_flows ADD tested_by text;

-- An identity that a provider vouched for and that nobody here has yet. The
-- person proves which account is theirs with its password.
CREATE TABLE system.unclaimed_identities (
    token_hash  text PRIMARY KEY,
    tenant_id   uuid NOT NULL,
    provider_id uuid NOT NULL,
    subject     text NOT NULL,
    expires_at  timestamptz NOT NULL,
    FOREIGN KEY (tenant_id, provider_id) REFERENCES system.oidc_providers (tenant_id, id)
);

-- E-mail addresses there belong to people who use the provider: typing one is
-- enough to be sent to it.
ALTER TABLE system.oidc_providers ADD domains text[] NOT NULL DEFAULT '{}';
