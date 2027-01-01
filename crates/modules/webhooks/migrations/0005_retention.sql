-- How long the messages of a service are kept as they came, and what is done then with what
-- they have about people. There is always an end.
ALTER TABLE webhooks.services
    ADD retention_days   int  NOT NULL DEFAULT 90 CHECK (retention_days > 0),
    ADD retention_action text NOT NULL DEFAULT 'anonymise'
        CHECK (retention_action IN ('anonymise', 'erase'));

-- The most that the tenant allows, for all its services. No row: it set none.
CREATE TABLE webhooks.limits (
    -- The same everywhere: the settings of a copy and those of the production meet.
    id       uuid PRIMARY KEY CHECK (id = '019f0000-0000-7000-8000-000000000011'),
    max_days int NOT NULL CHECK (max_days > 0)
);
SELECT kernel.track_table('webhooks.limits');
SELECT kernel.guard_settings('webhooks.limits');
