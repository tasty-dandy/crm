-- The custom properties of a tenant are more columns here, added by the
-- `schemas` module: name the columns in the queries.
CREATE TABLE contacts.contacts (
    id          uuid PRIMARY KEY,
    first_name  text,
    last_name   text NOT NULL,
    version     int NOT NULL DEFAULT 1,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);
CREATE INDEX contacts_name_idx ON contacts.contacts (lower(last_name), lower(first_name), id);
SELECT kernel.track_table('contacts.contacts');

-- Someone can work with several accounts, with a role in each. Accounts are
-- never deleted, so their id is enough: this module does not touch their table.
CREATE TABLE contacts.links (
    id         uuid PRIMARY KEY,
    contact_id uuid NOT NULL REFERENCES contacts.contacts (id),
    account_id uuid NOT NULL,
    job_title  text,
    UNIQUE (contact_id, account_id)
);
CREATE INDEX links_account_idx ON contacts.links (account_id);
SELECT kernel.track_table('contacts.links', 'contact_id');

-- Someone has several e-mails and several phones, each with a type. Every
-- tenant has its own two lists of types, which its administrators change.
CREATE TABLE contacts.email_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Kept by the e-mails, and by their history. Never changes.
    key         text NOT NULL UNIQUE,
    labels      jsonb NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz
);
SELECT kernel.track_table('contacts.email_types');

CREATE TABLE contacts.phone_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    key         text NOT NULL UNIQUE,
    labels      jsonb NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz
);
SELECT kernel.track_table('contacts.phone_types');

-- The lists every tenant starts with.
INSERT INTO contacts.email_types (key, labels, position)
VALUES ('work', '{"fr": "Professionnel", "en": "Work", "es": "Profesional",
                   "de": "Geschäftlich", "it": "Lavoro"}', 0),
       ('personal', '{"fr": "Personnel", "en": "Personal", "es": "Personal",
                       "de": "Privat", "it": "Personale"}', 1),
       ('other', '{"fr": "Autre", "en": "Other", "es": "Otro",
                    "de": "Sonstige", "it": "Altro"}', 2);
INSERT INTO contacts.phone_types (key, labels, position)
VALUES ('mobile', '{"fr": "Mobile", "en": "Mobile", "es": "Móvil",
                     "de": "Mobil", "it": "Cellulare"}', 0),
       ('landline', '{"fr": "Fixe", "en": "Landline", "es": "Fijo",
                       "de": "Festnetz", "it": "Fisso"}', 1),
       ('other', '{"fr": "Autre", "en": "Other", "es": "Otro",
                    "de": "Sonstige", "it": "Altro"}', 2);

CREATE TABLE contacts.emails (
    id         uuid PRIMARY KEY,
    contact_id uuid NOT NULL REFERENCES contacts.contacts (id),
    kind       text NOT NULL REFERENCES contacts.email_types (key),
    value      text NOT NULL,
    UNIQUE (contact_id, value)
);
CREATE INDEX emails_kind_idx ON contacts.emails (kind);
SELECT kernel.track_table('contacts.emails', 'contact_id');

CREATE TABLE contacts.phones (
    id         uuid PRIMARY KEY,
    contact_id uuid NOT NULL REFERENCES contacts.contacts (id),
    kind       text NOT NULL REFERENCES contacts.phone_types (key),
    value      text NOT NULL,
    UNIQUE (contact_id, value)
);
CREATE INDEX phones_kind_idx ON contacts.phones (kind);
SELECT kernel.track_table('contacts.phones', 'contact_id');
