-- Teams of the company. People are in one through their profile.
CREATE TABLE kernel.teams (
    id   uuid PRIMARY KEY,
    -- Several names can be exchanged at once.
    name text NOT NULL,
    CONSTRAINT teams_name_key UNIQUE (name) DEFERRABLE
);
SELECT kernel.track_table('kernel.teams');
SELECT kernel.guard_settings('kernel.teams');

ALTER TABLE kernel.profiles ADD COLUMN team_id uuid
    CONSTRAINT profiles_team_id_fkey REFERENCES kernel.teams (id) DEFERRABLE;
CREATE INDEX profiles_team_idx ON kernel.profiles (team_id);
