-- The last time that something happened about each contact, besides a change of their own
-- record: see `retention.rs`. Worked out from what the tenant already has.
CREATE TABLE contacts.activity (
    contact_id uuid PRIMARY KEY REFERENCES contacts.contacts (id),
    last_at    timestamptz NOT NULL
);
-- Up to when it was worked out.
CREATE TABLE contacts.activity_read (
    one  boolean PRIMARY KEY DEFAULT true CHECK (one),
    upto timestamptz NOT NULL
);
INSERT INTO contacts.activity_read (upto) VALUES ('-infinity');

-- Those who will be anonymised if nothing happens, and since when it is told.
CREATE TABLE contacts.announced (
    contact_id   uuid PRIMARY KEY REFERENCES contacts.contacts (id),
    announced_at timestamptz NOT NULL DEFAULT now()
);

-- Whom a message speaks of.
CREATE INDEX emails_value_idx ON contacts.emails (value);
CREATE INDEX phones_mark_idx ON contacts.phones (kernel.phone_mark(value));
