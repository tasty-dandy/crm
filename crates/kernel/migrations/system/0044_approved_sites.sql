-- The sites that the services of a contract may call in this environment, when a program
-- added the contract: a person looked at each one before. It is here, and not with the
-- settings: what was said in an environment says nothing in another one.
CREATE TABLE system.approved_sites (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- The setting that has the contract, and its name then: it may be gone since.
    contract_id uuid NOT NULL,
    labels      jsonb NOT NULL,
    -- `https://api.example.com`
    site        text NOT NULL,
    approved_by text NOT NULL DEFAULT system.current_actor(),
    approved_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (tenant_id, contract_id, site)
);
SELECT system.protect_table('system.approved_sites');
SELECT system.track_table('system.approved_sites');
