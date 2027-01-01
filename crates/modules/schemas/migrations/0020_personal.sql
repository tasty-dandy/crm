-- Whether the values of a field tell who someone is: they are emptied once this person is
-- anonymised. NULL where nobody can be: the records are not people, nor what they have. So
-- it is inside a group, which is emptied as a whole.
ALTER TABLE schemas.fields ADD COLUMN personal boolean;
-- Until someone says otherwise, all that was added to a contact is, and all that is sent
-- with an event.
UPDATE schemas.fields f SET personal = true
FROM schemas.schemas s
WHERE s.id = f.schema_id AND (
    s.target = 'contacts'
    OR s.target LIKE 'm\_%.event:%'
    OR EXISTS (SELECT FROM pg_constraint c
               WHERE c.contype = 'f' AND c.conrelid::regclass::text = s.target
                   AND c.confrelid = to_regclass('contacts.contacts')));
