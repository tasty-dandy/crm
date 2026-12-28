-- Tenants not open yet: what is needed to finish the job, whoever takes it up.
-- The row goes away once the tenant is open.
CREATE TABLE system.creations (
    tenant_id  uuid PRIMARY KEY REFERENCES system.tenants (id) ON DELETE CASCADE,
    -- Its first administrator, and the only person who sees it meanwhile. NULL
    -- when it is created from the command line.
    founder_id uuid REFERENCES system.users (id),
    culture    text NOT NULL,
    -- NULL as long as it goes on. The details are in the logs only.
    failure    text CHECK (failure IN ('unreachable', 'unexpected'))
);
CREATE INDEX creations_founder_idx ON system.creations (founder_id);
