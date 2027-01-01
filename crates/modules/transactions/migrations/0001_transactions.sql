-- What a module does with a message that another program sends: its steps, done in order,
-- each one in a table of the module. All of them are saved, or none is. Settings only.
CREATE TABLE transactions.transactions (
    id               uuid PRIMARY KEY,
    -- Key of the module. The program checks it: another block has them.
    module           text NOT NULL,
    -- The message: a method of a version of the contract of a service. Another block has
    -- the services. None of these ever changes.
    service_id       uuid NOT NULL,
    contract_version text NOT NULL,
    method           text NOT NULL,
    -- One more each time that it is saved.
    version          int NOT NULL CHECK (version > 0),
    -- [{"table": "m_sales.order", "action": "upsert", "key": ["number"], "script": "…"}]
    steps            jsonb NOT NULL
        CHECK (jsonb_typeof(steps) = 'array' AND jsonb_array_length(steps) > 0),
    -- A message is either done or not: only one transaction can tell.
    UNIQUE (service_id, contract_version, method)
);
SELECT kernel.track_table('transactions.transactions');
SELECT kernel.guard_settings('transactions.transactions');
