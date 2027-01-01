-- The public addresses where other programs send messages to an environment: one for
-- each service that its modules receive from. They are here, and not with the settings:
-- neither the git repository, nor a copy, nor a backup of the database ever has them.
CREATE TABLE system.receivers (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The setting that tells the service, and its name then: it may be gone since.
    service_id uuid NOT NULL,
    name       text NOT NULL,
    -- How the secret proves who sends: `hmac`, `api_key`. It is no good for another way.
    -- NULL without a secret: everything is refused.
    secret_for text,
    secret_at  timestamptz,
    CHECK ((secret_for IS NULL) = (secret_at IS NULL)),
    UNIQUE (tenant_id, service_id),
    UNIQUE (tenant_id, id)
);
SELECT system.protect_table('system.receivers');
SELECT system.track_table('system.receivers');

-- Apart, so that the history keeps neither the address nor the secret.
CREATE TABLE system.receiver_keys (
    receiver_id uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- End of the address. Administrators can read it again: it proves nothing alone.
    token       text NOT NULL,
    token_hash  text NOT NULL UNIQUE,
    -- Encrypted. Nobody reads it again.
    secret      bytea,
    FOREIGN KEY (tenant_id, receiver_id) REFERENCES system.receivers (tenant_id, id)
        ON DELETE CASCADE
);
SELECT system.protect_table('system.receiver_keys');
-- A message says nothing of its tenant: the address that it comes to does.
CREATE POLICY presented ON system.receiver_keys
    FOR SELECT USING (token_hash = system.presented_secret());

-- Messages that were refused, by quarter of an hour: the day of a tenant starts at its
-- own time. Nothing of what they held.
CREATE TABLE system.receiver_refusals (
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    service_id  uuid NOT NULL,
    quarter     timestamptz NOT NULL,
    count       int NOT NULL DEFAULT 1,
    last_at     timestamptz NOT NULL DEFAULT now(),
    last_reason text NOT NULL,
    PRIMARY KEY (tenant_id, service_id, quarter)
);
SELECT system.protect_table('system.receiver_refusals');
