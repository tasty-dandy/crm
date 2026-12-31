-- The outside services that a tenant describes in its modules: where to ask, what
-- to send, what to keep of the answer. Neither the key to one, nor whether a copy
-- really calls it, is here: see system.service_access.
CREATE TABLE services.services (
    id         uuid PRIMARY KEY,
    -- Key of the module that it belongs to. Never changes.
    module     text NOT NULL,
    -- Made from its name in English. Never changes.
    key        text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- One version per language: {"fr": "Trouver une adresse"}.
    labels     jsonb NOT NULL,
    -- See the type Definition of the program.
    definition jsonb NOT NULL,
    UNIQUE (module, key)
);
SELECT kernel.track_table('services.services');
SELECT kernel.guard_settings('services.services');

-- The tables whose new rows start with what a service finds.
CREATE TABLE services.fills (
    id      uuid PRIMARY KEY,
    -- Name of the table in the schemas: accounts.addresses.
    target  text NOT NULL UNIQUE,
    -- Full name of the service: m_postal:find_address.
    service text NOT NULL,
    -- Which field receives what: [{"output": "street", "field": "line1"}].
    fields  jsonb NOT NULL
);
SELECT kernel.track_table('services.fills');
SELECT kernel.guard_settings('services.fills');
