-- One of kernel.profiles, in the database of the tenant. The profile made from
-- a role has the same id: the invitations that wait stay good.
ALTER TABLE system.invitations RENAME COLUMN role_id TO profile_id;
