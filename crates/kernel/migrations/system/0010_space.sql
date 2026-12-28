-- Size of the database of each tenant, as last measured. Apart from the
-- tenants: a measure is not a change of theirs, and leaves no event.
CREATE TABLE system.tenant_sizes (
    tenant_id   uuid PRIMARY KEY REFERENCES system.tenants (id) ON DELETE CASCADE,
    bytes       bigint NOT NULL CHECK (bytes >= 0),
    measured_at timestamptz NOT NULL
);
