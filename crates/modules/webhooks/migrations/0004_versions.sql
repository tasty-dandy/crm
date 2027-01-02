-- The versions of the contract of a service: one, or two while the other program changes
-- from one to the next. Each one has its own contract, methods, marks and identifiers:
-- what is changed in one changes nothing in the other.
CREATE TABLE webhooks.versions (
    id          uuid PRIMARY KEY,
    service_id  uuid NOT NULL REFERENCES webhooks.services (id) DEFERRABLE,
    -- `v1`, then `v2`: never given twice, messages bear them for good.
    name        text NOT NULL CHECK (name ~ '^v[1-9][0-9]{0,5}$'),
    contract_id uuid NOT NULL REFERENCES webhooks.contracts (id) DEFERRABLE,
    exposed     jsonb NOT NULL CHECK (jsonb_typeof(exposed) = 'array'),
    personal    jsonb NOT NULL CHECK (jsonb_typeof(personal) = 'object'),
    identifiers jsonb NOT NULL CHECK (jsonb_typeof(identifiers) = 'object'),
    -- Its messages are not taken any more. Only the last one removed stays: it tells them
    -- from those of the version that is left.
    removed     boolean NOT NULL DEFAULT false,
    UNIQUE (service_id, name)
);
CREATE INDEX versions_contract_idx ON webhooks.versions (contract_id);

-- What the services have is their first version, with the same id: `upgrade` does the same
-- in `keys.rs` for the former versions of the settings.
INSERT INTO webhooks.versions (id, service_id, name, contract_id, exposed, personal, identifiers)
SELECT id, id, 'v1', contract_id, exposed, personal, identifiers FROM webhooks.services;
SELECT kernel.track_table('webhooks.versions', 'service_id');
SELECT kernel.guard_settings('webhooks.versions');

ALTER TABLE webhooks.services
    DROP contract_id,
    DROP exposed,
    DROP personal,
    DROP identifiers,
    -- Where the messages say which version they follow: a `field` at the top, or a
    -- `header`. NULL when they do not.
    ADD version_source  text CHECK (version_source IN ('field', 'header')),
    ADD version_name    text CHECK (version_name <> ''),
    -- What to do with one that may be of both.
    ADD unknown_version text NOT NULL DEFAULT 'error'
        CHECK (unknown_version IN ('error', 'oldest', 'newest')),
    ADD CHECK ((version_source IS NULL) = (version_name IS NULL));
