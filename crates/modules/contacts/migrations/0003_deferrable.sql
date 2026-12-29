-- A version of the settings removes and adds rows before all of them agree.
ALTER TABLE contacts.emails
    ALTER CONSTRAINT emails_kind_fkey DEFERRABLE;
ALTER TABLE contacts.phones
    ALTER CONSTRAINT phones_kind_fkey DEFERRABLE;
