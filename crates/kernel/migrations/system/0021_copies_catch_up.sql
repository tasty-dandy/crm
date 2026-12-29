-- A copy can take the last version too, to go on from there. It is then the one
-- in source_id that gets it, and nothing is backed up: its records are only for
-- trying.
ALTER TABLE system.settings_updates ADD in_copy boolean NOT NULL DEFAULT false;
