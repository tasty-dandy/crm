-- The contracts of other programs that the tenant has: the CRM only ever reads its own
-- copy. What is there never changes: another one takes its place.
CREATE TABLE webhooks.contracts (
    id         uuid PRIMARY KEY,
    -- Of the file that someone put in « Contrats entrants ».
    name       text,
    -- Where the other program publishes it. It belongs to the service that points to it.
    url        text,
    -- As they were read: [{"address": null, "text": "openapi: 3.1.0…"}]. The contract
    -- first, then the files that it leads to.
    files      jsonb NOT NULL CHECK (jsonb_typeof(files) = 'array'),
    CHECK (num_nonnulls(name, url) = 1)
);
CREATE UNIQUE INDEX contracts_name_idx ON webhooks.contracts (lower(name));
SELECT kernel.track_table('webhooks.contracts');
SELECT kernel.guard_settings('webhooks.contracts');

-- What sends data to the tenant.
CREATE TABLE webhooks.services (
    id          uuid PRIMARY KEY,
    name        text NOT NULL,
    contract_id uuid NOT NULL REFERENCES webhooks.contracts (id) DEFERRABLE,
    -- Names of the methods that the modules can use, in the order of the contract.
    exposed     jsonb NOT NULL CHECK (jsonb_typeof(exposed) = 'array'),
    -- What is about people, by model of the contract: {"#/components/schemas/Client":
    -- ["email"]}. Without any property, the whole model is.
    personal    jsonb NOT NULL CHECK (jsonb_typeof(personal) = 'object'),
    -- One more each time it is saved.
    version     int NOT NULL CHECK (version > 0)
);
CREATE UNIQUE INDEX services_name_idx ON webhooks.services (lower(name));
CREATE INDEX services_contract_idx ON webhooks.services (contract_id);
SELECT kernel.track_table('webhooks.services');
SELECT kernel.guard_settings('webhooks.services');
