-- What addresses are used for: each tenant has a list of its own, which its
-- administrators change.
CREATE TABLE accounts.address_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Kept by the addresses, and by their history. Never changes.
    key         text NOT NULL UNIQUE,
    labels      jsonb NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz
);
SELECT kernel.track_table('accounts.address_types');

-- The list every tenant starts with.
INSERT INTO accounts.address_types (key, labels, position)
VALUES ('billing', '{"fr": "Facturation", "en": "Billing", "es": "Facturación",
                      "de": "Rechnung", "it": "Fatturazione"}', 0),
       ('shipping', '{"fr": "Livraison", "en": "Delivery", "es": "Entrega",
                       "de": "Lieferung", "it": "Consegna"}', 1),
       ('other', '{"fr": "Autre", "en": "Other", "es": "Otra",
                    "de": "Sonstige", "it": "Altro"}', 2);

-- Industries: a tree that each tenant makes its own.
CREATE TABLE accounts.industries (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- The one it is a part of.
    parent_id   uuid REFERENCES accounts.industries (id),
    labels      jsonb NOT NULL,
    -- Among those of the same parent.
    position    int NOT NULL,
    archived_at timestamptz,
    CHECK (parent_id <> id)
);
CREATE INDEX industries_parent_idx ON accounts.industries (parent_id);
SELECT kernel.track_table('accounts.industries');

-- The custom properties of a tenant are more columns here, added by the
-- `schemas` module: name the columns in the queries.
CREATE TABLE accounts.accounts (
    id                  uuid PRIMARY KEY,
    name                text NOT NULL,
    status              text NOT NULL CHECK (status IN ('prospect', 'customer', 'inactive')),
    registration_number text,
    vat_number          text,
    website             text,
    industry_id         uuid REFERENCES accounts.industries (id),
    parent_id           uuid REFERENCES accounts.accounts (id),
    assigned_user_id    uuid REFERENCES kernel.members (user_id),
    version             int NOT NULL DEFAULT 1,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    archived_at         timestamptz,
    CHECK (parent_id <> id)
);
CREATE INDEX accounts_name_idx ON accounts.accounts (lower(name), id);
CREATE INDEX accounts_parent_idx ON accounts.accounts (parent_id);
CREATE INDEX accounts_industry_idx ON accounts.accounts (industry_id);
CREATE INDEX accounts_assigned_user_idx ON accounts.accounts (assigned_user_id);
SELECT kernel.track_table('accounts.accounts');

CREATE TABLE accounts.addresses (
    id          uuid PRIMARY KEY,
    account_id  uuid NOT NULL REFERENCES accounts.accounts (id),
    kind        text NOT NULL REFERENCES accounts.address_types (key),
    line1       text NOT NULL,
    line2       text,
    postal_code text,
    city        text NOT NULL,
    -- Of the reference in the system database: the program checks it.
    country     text NOT NULL
);
CREATE INDEX addresses_account_idx ON accounts.addresses (account_id, id);
CREATE INDEX addresses_kind_idx ON accounts.addresses (kind);
SELECT kernel.track_table('accounts.addresses', 'account_id');
