CREATE TABLE contacts.contacts (
    id          uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    first_name  text,
    last_name   text NOT NULL,
    email       text,
    phone       text,
    mobile      text,
    version     int NOT NULL DEFAULT 1,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (tenant_id, id)
);
CREATE INDEX contacts_name_idx
    ON contacts.contacts (tenant_id, lower(last_name), lower(first_name), id);
SELECT kernel.protect_table('contacts.contacts');
SELECT kernel.track_table('contacts.contacts');

-- Someone can work with several accounts, with a role in each. Accounts are
-- never deleted, so their id is enough: this module does not touch their table.
CREATE TABLE contacts.links (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    contact_id uuid NOT NULL,
    account_id uuid NOT NULL,
    job_title  text,
    UNIQUE (tenant_id, contact_id, account_id),
    FOREIGN KEY (tenant_id, contact_id) REFERENCES contacts.contacts (tenant_id, id)
);
CREATE INDEX links_account_idx ON contacts.links (tenant_id, account_id);
SELECT kernel.protect_table('contacts.links');
SELECT kernel.track_table('contacts.links', 'contact_id');

CREATE TABLE contacts.extended_values (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    contact_id uuid NOT NULL,
    field_id   uuid NOT NULL,
    value      jsonb NOT NULL,
    UNIQUE (tenant_id, contact_id, field_id),
    FOREIGN KEY (tenant_id, contact_id) REFERENCES contacts.contacts (tenant_id, id),
    FOREIGN KEY (tenant_id, field_id) REFERENCES schemas.fields (tenant_id, id)
);
CREATE INDEX extended_values_field_idx ON contacts.extended_values (tenant_id, field_id);
SELECT kernel.protect_table('contacts.extended_values');
SELECT kernel.track_table('contacts.extended_values', 'contact_id');
