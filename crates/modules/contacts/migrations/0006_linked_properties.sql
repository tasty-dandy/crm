-- Tenants add their own properties to the e-mails, the phones and the links with
-- accounts too.
SELECT kernel.allow_inner('contacts.emails');
SELECT kernel.allow_inner('contacts.phones');
SELECT kernel.allow_inner('contacts.links');
