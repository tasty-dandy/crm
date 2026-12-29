-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('contacts.email_types');
SELECT kernel.guard_settings('contacts.phone_types');
