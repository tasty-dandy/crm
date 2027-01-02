-- What was worked out for the contacts is now with that of any other type of record.
INSERT INTO kernel.activity (record_id, object, last_at)
    SELECT contact_id, 'contact', last_at FROM contacts.activity;
INSERT INTO kernel.activity_read (object, upto)
    SELECT 'contact', upto FROM contacts.activity_read;
INSERT INTO kernel.announced (record_id, object, announced_at)
    SELECT contact_id, 'contact', announced_at FROM contacts.announced;
DROP TABLE contacts.activity, contacts.activity_read, contacts.announced;
