-- What addresses are used for, and the industries, a tree: lists that each
-- tenant makes its own.
INSERT INTO schemas.lists (key, module, tree, labels) VALUES
    ('accounts.address_types', 'accounts', false,
     '{"fr": "Types d''adresse", "en": "Address types", "es": "Tipos de dirección",
       "de": "Adresstypen", "it": "Tipi di indirizzo"}'),
    ('accounts.industries', 'accounts', true,
     '{"fr": "Secteurs d''activité", "en": "Industries", "es": "Sectores de actividad",
       "de": "Branchen", "it": "Settori di attività"}');

-- What every tenant starts with.
INSERT INTO schemas.list_values (list, key, labels, position)
VALUES ('accounts.address_types', 'billing',
        '{"fr": "Facturation", "en": "Billing", "es": "Facturación",
          "de": "Rechnung", "it": "Fatturazione"}', 0),
       ('accounts.address_types', 'shipping',
        '{"fr": "Livraison", "en": "Delivery", "es": "Entrega",
          "de": "Lieferung", "it": "Consegna"}', 1),
       ('accounts.address_types', 'other',
        '{"fr": "Autre", "en": "Other", "es": "Otra",
          "de": "Sonstige", "it": "Altro"}', 2);

-- The custom properties of a tenant are more columns here, added by the
-- `schemas` module: name the columns in the queries.
CREATE TABLE accounts.accounts (
    id                  uuid PRIMARY KEY,
    name                text NOT NULL,
    status              text NOT NULL CHECK (status IN ('prospect', 'customer', 'inactive')),
    registration_number text,
    vat_number          text,
    website             text,
    industry_id         uuid,
    -- Always the same: with it, the key below refuses a value of another list.
    industry_list       text NOT NULL DEFAULT 'accounts.industries'
        CHECK (industry_list = 'accounts.industries'),
    parent_id           uuid REFERENCES accounts.accounts (id),
    assigned_user_id    uuid REFERENCES kernel.members (user_id),
    version             int NOT NULL DEFAULT 1,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    archived_at         timestamptz,
    CHECK (parent_id <> id),
    CONSTRAINT accounts_industry_id_fkey FOREIGN KEY (industry_list, industry_id)
        REFERENCES schemas.list_values (list, id) DEFERRABLE
);
CREATE INDEX accounts_name_idx ON accounts.accounts (lower(name), id);
CREATE INDEX accounts_parent_idx ON accounts.accounts (parent_id);
CREATE INDEX accounts_industry_idx ON accounts.accounts (industry_id);
CREATE INDEX accounts_assigned_user_idx ON accounts.accounts (assigned_user_id);
SELECT kernel.track_table('accounts.accounts');

CREATE TABLE accounts.addresses (
    id          uuid PRIMARY KEY,
    account_id  uuid NOT NULL REFERENCES accounts.accounts (id),
    kind        text NOT NULL,
    kind_list   text NOT NULL DEFAULT 'accounts.address_types'
        CHECK (kind_list = 'accounts.address_types'),
    line1       text NOT NULL,
    line2       text,
    postal_code text,
    city        text NOT NULL,
    -- Of the reference in the system database: the program checks it.
    country     text NOT NULL,
    CONSTRAINT addresses_kind_fkey FOREIGN KEY (kind_list, kind)
        REFERENCES schemas.list_values (list, key) DEFERRABLE
);
CREATE INDEX addresses_account_idx ON accounts.addresses (account_id, id);
CREATE INDEX addresses_kind_idx ON accounts.addresses (kind);
SELECT kernel.track_table('accounts.addresses', 'account_id');
