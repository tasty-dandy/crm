-- What a person lets an application or an agent do for them, here. They make them out of
-- their own rights. Not the profile of a member, that says what the person may do.
--
-- Theirs, and not settings: they stay out of the versions and of the copies, and are
-- changed even while the settings are locked.
CREATE TABLE kernel.access_profiles (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES kernel.members (user_id),
    name        text NOT NULL,
    -- Those that the person lost since are kept, without effect: they come back with them.
    permissions text[] NOT NULL,
    -- What the person could choose from when they last saved it: what they may do since
    -- is pointed out to them, and never given by itself.
    offered     text[] NOT NULL,
    CONSTRAINT access_profiles_name_key UNIQUE (user_id, name)
);
SELECT kernel.track_table('kernel.access_profiles', 'user_id');
