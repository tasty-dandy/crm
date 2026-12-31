-- What someone creates after signing up: it brings together their companies,
-- and receives what they may use. Its administrators do not enter those
-- companies for that reason only.
CREATE TABLE system.customers (
    id         uuid PRIMARY KEY,
    name       text NOT NULL,
    created_by uuid NOT NULL REFERENCES system.users (id),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE system.customer_admins (
    customer_id uuid NOT NULL REFERENCES system.customers (id),
    user_id     uuid NOT NULL REFERENCES system.users (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, user_id)
);
CREATE INDEX customer_admins_user_idx ON system.customer_admins (user_id);

-- Recent sign-ups, by network address. Kept for a quarter of an hour.
CREATE TABLE system.sign_ups (
    address    text PRIMARY KEY,
    attempts   int NOT NULL,
    started_at timestamptz NOT NULL DEFAULT now()
);

-- Whether people must prove that their e-mail address is theirs. Nothing can
-- turn it on as long as the CRM sends no e-mail.
ALTER TABLE system.site ADD validate_emails boolean NOT NULL DEFAULT false;

-- /inscription is the page where people sign up.
CREATE OR REPLACE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'compte', 'connexion',
                    'crm', 'health', 'inscription', 'invitation', 'login', 'relais', 'static',
                    'support', 'www')
$$;
