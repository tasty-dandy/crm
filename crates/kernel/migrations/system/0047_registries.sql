-- The registries where the modules of the companies may take services written in Rust.
-- Whoever administers the CRM allows them, for all the companies at once.
CREATE TABLE system.registries (
    id         uuid PRIMARY KEY,
    name       text NOT NULL,
    -- Without https://. It can stop at an account or a folder: `ghcr.io/example`.
    address    text NOT NULL CONSTRAINT registries_address_key UNIQUE,
    -- NULL when anyone can read it.
    username   text,
    -- Encrypted.
    access_key bytea,
    key_at     timestamptz,
    CHECK ((username IS NULL) = (access_key IS NULL) AND (username IS NULL) = (key_at IS NULL))
);
CREATE UNIQUE INDEX registries_name_key ON system.registries (lower(name));

-- Who allowed, changed or took away a registry. Nothing here tells a key.
CREATE TABLE system.registry_changes (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- No foreign key: the trace outlives the registry, and names nobody by itself.
    registry_id uuid NOT NULL,
    user_id     uuid NOT NULL,
    at          timestamptz NOT NULL DEFAULT now(),
    change      text NOT NULL CHECK (change IN ('added', 'changed', 'removed')),
    -- As they were then.
    name        text NOT NULL,
    address     text NOT NULL,
    -- What was changed: `name`, `address`, `access`.
    what        text[] NOT NULL DEFAULT '{}'
);
SELECT system.make_append_only('system.registry_changes');

-- The files of services that a company took, each one once, whoever uses it. They are never
-- deleted: a copy, a former version of a module or a backup that comes back can need any of
-- them, and the registry may be gone by then.
CREATE TABLE system.service_files (
    -- Their SHA-256, in hexadecimal: what they are, bit for bit.
    digest  text PRIMARY KEY CHECK (digest ~ '^[0-9a-f]{64}$'),
    content bytea NOT NULL,
    kept_at timestamptz NOT NULL DEFAULT now()
);
-- It is compressed only to be read whole each time.
ALTER TABLE system.service_files ALTER content SET STORAGE EXTERNAL;
SELECT system.make_append_only('system.service_files');
