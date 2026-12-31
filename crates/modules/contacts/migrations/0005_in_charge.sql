-- As for the accounts: a member can be in charge of a contact, or nobody.
ALTER TABLE contacts.contacts ADD assigned_user_id uuid REFERENCES kernel.members (user_id);
CREATE INDEX contacts_assigned_user_idx ON contacts.contacts (assigned_user_id);
