-- What other programs can be asked, as they tell it in OpenAPI. The CRM only ever reads
-- its own copy: whatever they change changes nothing here until someone reads it again.
CREATE TABLE services.contracts (
    id      uuid PRIMARY KEY,
    -- Key of the module that it belongs to. Never changes.
    module  text NOT NULL,
    -- Made from its first name. Never changes.
    key     text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    name    text NOT NULL,
    -- Where it is published. Null for a file that someone gave.
    url     text,
    -- The one of its sites that is called, chosen by whoever added it.
    site    text NOT NULL,
    -- As they were read: [{"address": null, "text": "openapi: 3.1.0…"}]. The contract
    -- first, then the files that it leads to.
    files   jsonb NOT NULL CHECK (jsonb_typeof(files) = 'array'),
    read_at timestamptz NOT NULL,
    UNIQUE (module, key)
);
CREATE UNIQUE INDEX contracts_name_idx ON services.contracts (module, lower(name));
SELECT kernel.track_table('services.contracts');
SELECT kernel.guard_settings('services.contracts');
