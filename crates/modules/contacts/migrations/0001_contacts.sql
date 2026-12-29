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
-- tenant makes these two lists its own.
INSERT INTO schemas.lists (key, module, labels) VALUES
    ('contacts.email_types', 'contacts',
     '{"fr": "Types d''e-mail", "en": "Email types", "es": "Tipos de correo electrónico",
       "de": "E-Mail-Typen", "it": "Tipi di e-mail"}'),
    ('contacts.phone_types', 'contacts',
     '{"fr": "Types de téléphone", "en": "Phone types", "es": "Tipos de teléfono",
       "de": "Telefontypen", "it": "Tipi di telefono"}');

-- What every tenant starts with.
INSERT INTO schemas.list_values (list, key, labels, position)
VALUES ('contacts.email_types', 'work',
        '{"fr": "Professionnel", "en": "Work", "es": "Profesional",
          "de": "Geschäftlich", "it": "Lavoro"}', 0),
       ('contacts.email_types', 'personal',
        '{"fr": "Personnel", "en": "Personal", "es": "Personal",
          "de": "Privat", "it": "Personale"}', 1),
       ('contacts.email_types', 'other',
        '{"fr": "Autre", "en": "Other", "es": "Otro",
          "de": "Sonstige", "it": "Altro"}', 2),
       ('contacts.phone_types', 'mobile',
        '{"fr": "Mobile", "en": "Mobile", "es": "Móvil",
          "de": "Mobil", "it": "Cellulare"}', 0),
       ('contacts.phone_types', 'landline',
        '{"fr": "Fixe", "en": "Landline", "es": "Fijo",
          "de": "Festnetz", "it": "Fisso"}', 1),
       ('contacts.phone_types', 'other',
        '{"fr": "Autre", "en": "Other", "es": "Otro",
          "de": "Sonstige", "it": "Altro"}', 2);

CREATE TABLE contacts.emails (
    id         uuid PRIMARY KEY,
    contact_id uuid NOT NULL REFERENCES contacts.contacts (id),
    kind       text NOT NULL,
    -- Always the same: with it, the key below refuses a value of another list.
    kind_list  text NOT NULL DEFAULT 'contacts.email_types'
        CHECK (kind_list = 'contacts.email_types'),
    value      text NOT NULL,
    UNIQUE (contact_id, value),
    CONSTRAINT emails_kind_fkey FOREIGN KEY (kind_list, kind)
        REFERENCES schemas.list_values (list, key) DEFERRABLE
);
CREATE INDEX emails_kind_idx ON contacts.emails (kind);
SELECT kernel.track_table('contacts.emails', 'contact_id');

CREATE TABLE contacts.phones (
    id         uuid PRIMARY KEY,
    contact_id uuid NOT NULL REFERENCES contacts.contacts (id),
    kind       text NOT NULL,
    kind_list  text NOT NULL DEFAULT 'contacts.phone_types'
        CHECK (kind_list = 'contacts.phone_types'),
    value      text NOT NULL,
    UNIQUE (contact_id, value),
    CONSTRAINT phones_kind_fkey FOREIGN KEY (kind_list, kind)
        REFERENCES schemas.list_values (list, key) DEFERRABLE
);
CREATE INDEX phones_kind_idx ON contacts.phones (kind);
SELECT kernel.track_table('contacts.phones', 'contact_id');
