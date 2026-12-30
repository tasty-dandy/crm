-- What a member gets in one go: a role for now, and other things later. Each
-- member has one, instead of a role of their own.
CREATE TABLE kernel.profiles (
    id      uuid PRIMARY KEY,
    -- Several names can be exchanged at once.
    name    text NOT NULL,
    role_id uuid NOT NULL,
    -- Those that every tenant has. The program names them.
    builtin text CHECK (builtin IN ('admin', 'default')),
    CONSTRAINT profiles_name_key UNIQUE (name) DEFERRABLE,
    CONSTRAINT profiles_builtin_key UNIQUE (builtin) DEFERRABLE,
    CONSTRAINT profiles_role_id_fkey FOREIGN KEY (role_id)
        REFERENCES kernel.roles (id) DEFERRABLE
);
CREATE INDEX profiles_role_idx ON kernel.profiles (role_id);
SELECT kernel.track_table('kernel.profiles');
SELECT kernel.guard_settings('kernel.profiles');

-- Each role becomes a profile, with the same id: whoever had the role, and
-- whoever is invited with it, now has the profile. Nobody's rights change. The
-- versions of the settings recorded before are read in the same way.
INSERT INTO kernel.profiles (id, name, role_id, builtin)
SELECT id, name, id, CASE WHEN is_admin THEN 'admin' WHEN is_default THEN 'default' END
FROM kernel.roles;

ALTER TABLE kernel.members DROP CONSTRAINT members_role_id_fkey;
ALTER TABLE kernel.members RENAME COLUMN role_id TO profile_id;
ALTER TABLE kernel.members ADD CONSTRAINT members_profile_id_fkey
    FOREIGN KEY (profile_id) REFERENCES kernel.profiles (id) DEFERRABLE;
