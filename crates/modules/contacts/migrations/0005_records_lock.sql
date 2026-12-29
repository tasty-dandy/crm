-- Refused while the settings of the tenant are being changed.
SELECT kernel.guard_records('contacts.contacts');
SELECT kernel.guard_records('contacts.links');
SELECT kernel.guard_records('contacts.emails');
SELECT kernel.guard_records('contacts.phones');
