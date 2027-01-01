-- How the CRM sends its e-mails: through a Listmonk, the same one for all the tenants. No
-- row while there is none: people then hand over the links themselves.
CREATE TABLE system.mailer (
    -- A single row.
    single       boolean PRIMARY KEY DEFAULT true CHECK (single),
    -- What the encrypted key is bound to.
    id           uuid NOT NULL,
    address      text NOT NULL,
    api_user     text NOT NULL,
    access_key   bytea NOT NULL,
    sender_name  text NOT NULL,
    sender_email text NOT NULL,
    -- The template of Listmonk that only shows what the CRM gives it.
    template_id  bigint NOT NULL,
    -- Of the last trial that left.
    tried_at     timestamptz
);

-- The e-mails that wait for their turn, and what became of the others.
CREATE TABLE system.emails (
    id           uuid PRIMARY KEY,
    -- For whom it is sent. NULL for the CRM itself.
    tenant_id    uuid REFERENCES system.tenants (id) ON DELETE CASCADE,
    -- The invitation that it carries, if it carries one.
    about        uuid,
    message      text NOT NULL,
    recipient    text NOT NULL,
    -- Encrypted: it has a link that opens something. Gone as soon as it is of no use.
    content      bytea,
    state        text NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'sent', 'failed')),
    -- Of the last try. See the type ServiceFailure of the kernel.
    failure      jsonb,
    attempts     int NOT NULL DEFAULT 0,
    -- Since when it is tried: it is given up after a while, until someone asks again.
    tried_since  timestamptz NOT NULL DEFAULT now(),
    next_at      timestamptz NOT NULL DEFAULT now(),
    -- Its link opens nothing any more after that.
    useful_until timestamptz NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    ended_at     timestamptz,
    CHECK ((state = 'waiting') = (ended_at IS NULL)),
    CHECK (state <> 'waiting' OR content IS NOT NULL)
);
CREATE INDEX emails_waiting_idx ON system.emails (next_at) WHERE state = 'waiting';
CREATE INDEX emails_about_idx ON system.emails (about);

-- What a tenant writes instead of the text of the CRM, in one language.
CREATE TABLE system.email_texts (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    message   text NOT NULL,
    language  text NOT NULL,
    subject   text NOT NULL,
    body      text NOT NULL,
    button    text NOT NULL,
    UNIQUE (tenant_id, message, language)
);
SELECT system.protect_table('system.email_texts');
SELECT system.track_table('system.email_texts');

-- The same for all the e-mails of a tenant.
CREATE TABLE system.email_looks (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL UNIQUE DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- Such as `#2350c9`. NULL for that of the CRM.
    color     text,
    -- One of system.email_logos.
    logo_id   uuid
);
SELECT system.protect_table('system.email_looks');
SELECT system.track_table('system.email_looks');

-- Apart, so that the history does not keep the pictures.
CREATE TABLE system.email_logos (
    id        uuid PRIMARY KEY,
    tenant_id uuid NOT NULL UNIQUE DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    kind      text NOT NULL,
    content   bytea NOT NULL
);
SELECT system.protect_table('system.email_logos');
-- Whoever reads an e-mail sees it, without signing in: its address is enough.
CREATE POLICY presented_logo ON system.email_logos
    FOR SELECT USING (id::text = system.presented_secret());

-- That of the e-mail, if one was sent.
ALTER TABLE system.invitations ADD language text;
ALTER TABLE system.customer_invitations ADD language text;

-- Links to choose a new password. Each works once.
CREATE TABLE system.password_resets (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES system.users (id) ON DELETE CASCADE,
    token_hash text NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL
);
CREATE INDEX password_resets_user_idx ON system.password_resets (user_id);

-- /mot-de-passe is the page where people choose a new one.
CREATE OR REPLACE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'compte', 'connexion',
                    'crm', 'health', 'inscription', 'invitation', 'login', 'mot-de-passe',
                    'relais', 'static', 'support', 'www')
$$;
