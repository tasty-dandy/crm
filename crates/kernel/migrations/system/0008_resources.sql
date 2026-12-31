-- What the administrator of the CRM lets a customer account use for its
-- tenants. Without a row, it can create none.
CREATE TABLE system.customer_resources (
    customer_id uuid PRIMARY KEY REFERENCES system.customers (id) ON DELETE CASCADE,
    -- Where its next tenants go. Those that it has stay where they are.
    server_id   uuid NOT NULL REFERENCES system.servers (id),
    tenants     int NOT NULL CHECK (tenants > 0),
    -- For all its tenants together, in billions of bytes.
    space_gb    int NOT NULL CHECK (space_gb > 0)
);
CREATE INDEX customer_resources_server_idx ON system.customer_resources (server_id);

-- NULL for a tenant that belongs to no customer account.
ALTER TABLE system.tenants ADD customer_id uuid REFERENCES system.customers (id);
CREATE INDEX tenants_customer_idx ON system.tenants (customer_id);
