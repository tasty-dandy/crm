-- Someone has several e-mails and several phones, each with a type. Every
-- tenant has its own two lists of types, which its administrators change.
CREATE TABLE contacts.email_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    -- Kept by the e-mails, and by their history. Never changes.
    key         text NOT NULL,
    labels      jsonb NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz,
    UNIQUE (tenant_id, key)
);
SELECT kernel.protect_table('contacts.email_types');
SELECT kernel.track_table('contacts.email_types');

CREATE TABLE contacts.phone_types (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    key         text NOT NULL,
    labels      jsonb NOT NULL,
    position    int NOT NULL,
    archived_at timestamptz,
    UNIQUE (tenant_id, key)
);
SELECT kernel.protect_table('contacts.phone_types');
SELECT kernel.track_table('contacts.phone_types');

CREATE TABLE contacts.emails (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    contact_id uuid NOT NULL,
    kind       text NOT NULL,
    value      text NOT NULL,
    UNIQUE (tenant_id, contact_id, value),
    FOREIGN KEY (tenant_id, contact_id) REFERENCES contacts.contacts (tenant_id, id),
    FOREIGN KEY (tenant_id, kind) REFERENCES contacts.email_types (tenant_id, key)
);
CREATE INDEX emails_kind_idx ON contacts.emails (tenant_id, kind);
SELECT kernel.protect_table('contacts.emails');
SELECT kernel.track_table('contacts.emails', 'contact_id');

CREATE TABLE contacts.phones (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT kernel.current_tenant() REFERENCES kernel.tenants (id),
    contact_id uuid NOT NULL,
    kind       text NOT NULL,
    value      text NOT NULL,
    UNIQUE (tenant_id, contact_id, value),
    FOREIGN KEY (tenant_id, contact_id) REFERENCES contacts.contacts (tenant_id, id),
    FOREIGN KEY (tenant_id, kind) REFERENCES contacts.phone_types (tenant_id, key)
);
CREATE INDEX phones_kind_idx ON contacts.phones (tenant_id, kind);
SELECT kernel.protect_table('contacts.phones');
SELECT kernel.track_table('contacts.phones', 'contact_id');

-- The lists every tenant starts with.
CREATE FUNCTION contacts.add_first_types(tenant uuid) RETURNS void
LANGUAGE sql
AS $$
    INSERT INTO contacts.email_types (tenant_id, key, labels, position)
    VALUES (tenant, 'work', '{"fr": "Professionnel", "en": "Work", "es": "Profesional",
                              "de": "Geschäftlich", "it": "Lavoro"}', 0),
           (tenant, 'personal', '{"fr": "Personnel", "en": "Personal", "es": "Personal",
                                  "de": "Privat", "it": "Personale"}', 1),
           (tenant, 'other', '{"fr": "Autre", "en": "Other", "es": "Otro",
                               "de": "Sonstige", "it": "Altro"}', 2);
    INSERT INTO contacts.phone_types (tenant_id, key, labels, position)
    VALUES (tenant, 'mobile', '{"fr": "Mobile", "en": "Mobile", "es": "Móvil",
                                "de": "Mobil", "it": "Cellulare"}', 0),
           (tenant, 'landline', '{"fr": "Fixe", "en": "Landline", "es": "Fijo",
                                  "de": "Festnetz", "it": "Fisso"}', 1),
           (tenant, 'other', '{"fr": "Autre", "en": "Other", "es": "Otro",
                               "de": "Sonstige", "it": "Altro"}', 2);
$$;

CREATE FUNCTION contacts.prepare_tenant() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM contacts.add_first_types(NEW.id);
    RETURN NULL;
END
$$;
CREATE TRIGGER prepare_contacts AFTER INSERT ON kernel.tenants
    FOR EACH ROW EXECUTE FUNCTION contacts.prepare_tenant();

-- What was typed moves to the new tables. The old columns are emptied in the
-- same operation, so that each past state holds these values exactly once.
-- No event: nothing changes for people. Their ids, made from that of the
-- contact, keep them before those added later.
DO $$
DECLARE
    tenant uuid;
BEGIN
    FOR tenant IN SELECT id FROM kernel.tenants LOOP
        PERFORM kernel.migrate_as_tenant(tenant);
        PERFORM contacts.add_first_types(tenant);
        INSERT INTO contacts.emails (id, contact_id, kind, value)
        SELECT id, id, 'work', email FROM contacts.contacts WHERE email IS NOT NULL;
        INSERT INTO contacts.phones (id, contact_id, kind, value)
        SELECT id, id, 'mobile', mobile FROM contacts.contacts WHERE mobile IS NOT NULL;
        INSERT INTO contacts.phones (id, contact_id, kind, value)
        SELECT overlay(id::text PLACING '8' FROM 15 FOR 1)::uuid, id, 'landline', phone
        FROM contacts.contacts WHERE phone IS NOT NULL
        ON CONFLICT (tenant_id, contact_id, value) DO NOTHING;
        UPDATE contacts.contacts SET email = NULL, phone = NULL, mobile = NULL
        WHERE email IS NOT NULL OR phone IS NOT NULL OR mobile IS NOT NULL;
    END LOOP;
END
$$;
ALTER TABLE contacts.contacts
    DROP COLUMN email,
    DROP COLUMN phone,
    DROP COLUMN mobile;
