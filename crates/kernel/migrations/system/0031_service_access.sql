-- What an environment has of its own for the outside services that its modules
-- call. It is here, and not with the settings: neither the git repository, nor a
-- copy, nor a backup of the database ever has it.
CREATE TABLE system.service_access (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The setting that tells the service, and its name then: it may be gone since.
    service_id uuid NOT NULL,
    labels     jsonb NOT NULL,
    -- The site that the key was given for, and the only one that gets it. NULL
    -- without a key.
    site       text,
    key_at     timestamptz,
    -- In a copy: a service that changes something elsewhere is really called.
    live       boolean NOT NULL DEFAULT false,
    CHECK ((site IS NULL) = (key_at IS NULL)),
    UNIQUE (tenant_id, service_id),
    UNIQUE (tenant_id, id)
);
SELECT system.protect_table('system.service_access');
SELECT system.track_table('system.service_access');

-- Encrypted, and apart so that no key is kept in the history.
CREATE TABLE system.service_keys (
    access_id  uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    access_key bytea NOT NULL,
    FOREIGN KEY (tenant_id, access_id) REFERENCES system.service_access (tenant_id, id)
        ON DELETE CASCADE
);
SELECT system.protect_table('system.service_keys');

-- Why the last call failed, and since when. Nobody decided it: it is not in the
-- history. No row while everything goes well.
CREATE TABLE system.service_failures (
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    service_id uuid NOT NULL,
    -- See the type ServiceFailure of the kernel.
    failure    jsonb NOT NULL,
    since      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant_id, service_id)
);
SELECT system.protect_table('system.service_failures');
