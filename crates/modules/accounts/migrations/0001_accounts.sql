CREATE TABLE accounts.accounts (
    id                  uuid PRIMARY KEY,
    tenant_id           uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    name                text NOT NULL,
    status              text NOT NULL CHECK (status IN ('prospect', 'customer', 'inactive')),
    registration_number text,
    vat_number          text,
    website             text,
    phone               text,
    industry            text,
    parent_id           uuid,
    version             int NOT NULL DEFAULT 1,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    archived_at         timestamptz,
    UNIQUE (tenant_id, id),
    -- Foreign keys ignore row-level security: including the tenant is what
    -- prevents a link to another tenant's account.
    FOREIGN KEY (tenant_id, parent_id) REFERENCES accounts.accounts (tenant_id, id),
    CHECK (parent_id <> id)
);
CREATE INDEX accounts_name_idx ON accounts.accounts (tenant_id, lower(name), id);
CREATE INDEX accounts_parent_idx ON accounts.accounts (tenant_id, parent_id);
SELECT kernel.protect_table('accounts.accounts');

CREATE TABLE accounts.addresses (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    account_id  uuid NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('billing', 'shipping', 'other')),
    line1       text NOT NULL,
    line2       text,
    postal_code text,
    city        text NOT NULL,
    country     text NOT NULL,
    FOREIGN KEY (tenant_id, account_id) REFERENCES accounts.accounts (tenant_id, id)
);
CREATE INDEX addresses_account_idx ON accounts.addresses (tenant_id, account_id, id);
SELECT kernel.protect_table('accounts.addresses');
