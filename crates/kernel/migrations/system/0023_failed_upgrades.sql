-- Tenants whose database could not be brought to the version of the CRM. They
-- stay closed. The row goes away as soon as it works.
CREATE TABLE system.failed_upgrades (
    tenant_id uuid PRIMARY KEY REFERENCES system.tenants (id) ON DELETE CASCADE,
    error     text NOT NULL,
    failed_at timestamptz NOT NULL DEFAULT now()
);
