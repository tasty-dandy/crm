ALTER TABLE accounts.accounts
    ADD COLUMN schema_id uuid,
    ADD FOREIGN KEY (tenant_id, schema_id) REFERENCES schemas.schemas (tenant_id, id);
CREATE INDEX accounts_schema_idx ON accounts.accounts (tenant_id, schema_id);

-- One row per account and custom property. The value is JSON so that a
-- property can hold a list or a nested structure; its type is checked against
-- the schema before being written.
CREATE TABLE accounts.account_extended_values (
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    account_id uuid NOT NULL,
    field_id   uuid NOT NULL,
    value      jsonb NOT NULL,
    PRIMARY KEY (tenant_id, account_id, field_id),
    FOREIGN KEY (tenant_id, account_id) REFERENCES accounts.accounts (tenant_id, id),
    FOREIGN KEY (tenant_id, field_id) REFERENCES schemas.fields (tenant_id, id)
);
CREATE INDEX account_extended_values_field_idx
    ON accounts.account_extended_values (tenant_id, field_id);
SELECT kernel.protect_table('accounts.account_extended_values');
