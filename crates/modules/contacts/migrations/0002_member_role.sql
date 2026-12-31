-- What the members do with the records of this module.
UPDATE kernel.roles
SET permissions = permissions || ARRAY['contacts.read', 'contacts.write', 'contacts.archive']
WHERE is_default;
