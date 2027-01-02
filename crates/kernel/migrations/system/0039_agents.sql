-- Agents that a person connects by signing in, without copying a key (OAuth 2.1).
--
-- An agent introduces itself before anyone is there: this belongs to no tenant, and opens
-- nothing. Those that nobody ever let in are forgotten.
CREATE TABLE system.agent_clients (
    id            uuid PRIMARY KEY,
    -- As it calls itself: nobody checked it.
    name          text NOT NULL,
    -- The only addresses where people are sent back.
    redirect_uris text[] NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    let_in_at     timestamptz
);

-- What a person just accepted, until the agent comes for it. Each is good once.
CREATE TABLE system.agent_codes (
    code_hash         text PRIMARY KEY,
    tenant_id         uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    user_id           uuid NOT NULL REFERENCES system.users (id),
    client_id         uuid NOT NULL REFERENCES system.agent_clients (id),
    redirect_uri      text NOT NULL,
    -- SHA-256 of a secret that only the agent has.
    challenge         text NOT NULL,
    -- In the database of the tenant.
    access_profile_id uuid NOT NULL,
    expires_at        timestamptz NOT NULL
);
SELECT system.protect_table('system.agent_codes');
CREATE POLICY presented_code ON system.agent_codes
    FOR SELECT USING (code_hash = system.presented_secret());

-- As system.connection_keys, for the connections of agents. Same id as in
-- kernel.connections. Without it, none of its tokens is left.
CREATE TABLE system.agent_grants (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    user_id    uuid NOT NULL REFERENCES system.users (id),
    client_id  uuid NOT NULL REFERENCES system.agent_clients (id)
);
CREATE INDEX agent_grants_user_idx ON system.agent_grants (tenant_id, user_id);
SELECT system.protect_table('system.agent_grants');

CREATE TABLE system.agent_tokens (
    token_hash  text PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    grant_id    uuid NOT NULL REFERENCES system.agent_grants (id) ON DELETE CASCADE,
    -- One opens the CRM for a short time, the other gets new ones.
    kind        text NOT NULL CHECK (kind IN ('access', 'refresh')),
    expires_at  timestamptz,
    -- Kept a while: seen again later, someone else has it.
    replaced_at timestamptz,
    CHECK ((kind = 'access') = (expires_at IS NOT NULL))
);
CREATE INDEX agent_tokens_grant_idx ON system.agent_tokens (grant_id);
SELECT system.protect_table('system.agent_tokens');
CREATE POLICY presented_token ON system.agent_tokens
    FOR SELECT USING (token_hash = system.presented_secret());

-- /autoriser is the page where a person lets an agent in.
CREATE OR REPLACE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'autoriser', 'compte',
                    'connexion', 'crm', 'health', 'inscription', 'invitation', 'login',
                    'ma-connexion', 'mot-de-passe', 'relais', 'static', 'support', 'www')
$$;
