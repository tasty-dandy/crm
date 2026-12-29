-- What the members do with the records of this module.
UPDATE kernel.roles
SET permissions = permissions || ARRAY['accounts.read', 'accounts.write', 'accounts.archive']
WHERE is_default;
