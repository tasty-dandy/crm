-- The code that someone gives besides their password. No row for those who have none.
CREATE TABLE system.second_factors (
    user_id    uuid PRIMARY KEY REFERENCES system.users (id) ON DELETE CASCADE,
    -- What the encrypted key is bound to.
    id         uuid NOT NULL,
    -- Shared with the application on their phone.
    secret     bytea NOT NULL,
    -- The half minute of the last code used: each is good once.
    last_step  bigint NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Instead of the phone, when it is lost. Each is good once.
CREATE TABLE system.backup_codes (
    user_id   uuid NOT NULL REFERENCES system.second_factors (user_id) ON DELETE CASCADE,
    code_hash text NOT NULL,
    PRIMARY KEY (user_id, code_hash)
);

-- Keys that were shown, until a first code proves that the phone has them.
CREATE TABLE system.second_factors_to_prove (
    user_id    uuid PRIMARY KEY REFERENCES system.users (id) ON DELETE CASCADE,
    id         uuid NOT NULL,
    secret     bytea NOT NULL,
    expires_at timestamptz NOT NULL
);

-- Whether a code was given to open it.
ALTER TABLE system.sessions ADD code_given boolean NOT NULL DEFAULT false;

-- How people enter a tenant. Its copies follow it.
ALTER TABLE system.tenants
    ADD requires_code boolean NOT NULL DEFAULT false,
    -- The only way in. Administrators keep their password and their code, for when it is down.
    ADD only_provider_id uuid,
    ADD FOREIGN KEY (id, only_provider_id) REFERENCES system.oidc_providers (tenant_id, id)
        ON DELETE SET NULL (only_provider_id);

-- Administrators who entered without the provider imposed, told once for each time they
-- signed in.
CREATE TABLE system.rescue_entries (
    group_id   uuid NOT NULL,
    tenant_id  uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, tenant_id)
);

-- /ma-connexion is the page where each one sets their code.
CREATE OR REPLACE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'compte', 'connexion',
                    'crm', 'health', 'inscription', 'invitation', 'login', 'ma-connexion',
                    'mot-de-passe', 'relais', 'static', 'support', 'www')
$$;
