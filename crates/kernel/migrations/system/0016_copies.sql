-- A copy is a tenant like the others, made from another to try settings.
-- NULL for one where people work for good.
ALTER TABLE system.tenants ADD production_id uuid REFERENCES system.tenants (id);
CREATE INDEX tenants_production_idx ON system.tenants (production_id);

-- What a customer account may use for its copies, apart from its tenants: one
-- that grows too much never gets in the way of work. Without a row, none.
CREATE TABLE system.customer_copies (
    customer_id uuid PRIMARY KEY REFERENCES system.customers (id) ON DELETE CASCADE,
    -- Both NULL without limit.
    copies      int CHECK (copies > 0),
    -- For all of them together, in billions of bytes.
    space_gb    int CHECK (space_gb > 0),
    CHECK ((copies IS NULL) = (space_gb IS NULL))
);

-- Where they can go: one is chosen for each copy.
CREATE TABLE system.customer_copy_servers (
    customer_id uuid NOT NULL REFERENCES system.customer_copies (customer_id) ON DELETE CASCADE,
    server_id   uuid NOT NULL REFERENCES system.servers (id),
    PRIMARY KEY (customer_id, server_id)
);
CREATE INDEX customer_copy_servers_server_idx ON system.customer_copy_servers (server_id);

-- What each customer account can fill on each server. The space of the copies
-- counts on every one of theirs: nobody knows where they will go.
CREATE VIEW system.server_shares AS
    SELECT server_id, customer_id, space_gb FROM system.customer_resources
    UNION ALL
    SELECT s.server_id, s.customer_id, c.space_gb
    FROM system.customer_copy_servers s JOIN system.customer_copies c USING (customer_id);
