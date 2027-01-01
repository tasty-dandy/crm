-- The programs that work for a person here: each has one of their access profiles, and
-- never does more than it allows, nor than the person may do at that time.
--
-- As the access profiles, they are neither settings nor copied. They are never deleted: the
-- history names them, even once cut off.
CREATE TABLE kernel.connections (
    id                uuid PRIMARY KEY,
    user_id           uuid NOT NULL REFERENCES kernel.members (user_id),
    kind              text NOT NULL CHECK (kind IN ('key', 'agent')),
    name              text NOT NULL,
    -- None once it is deleted, which only what no longer works allows.
    access_profile_id uuid REFERENCES kernel.access_profiles (id),
    created_at        timestamptz NOT NULL DEFAULT now(),
    -- It works until the end of that day, where the tenant is. For ever without one.
    last_day          date,
    -- For good.
    cut_at            timestamptz
);
CREATE INDEX connections_user_idx ON kernel.connections (user_id);
CREATE INDEX connections_access_profile_idx ON kernel.connections (access_profile_id);
SELECT kernel.track_table('kernel.connections', 'user_id');

-- When each was last used, to the minute. Apart: this has nothing to do in the history.
CREATE TABLE kernel.connection_uses (
    connection_id uuid PRIMARY KEY REFERENCES kernel.connections (id),
    last_at       timestamptz NOT NULL
);

-- The connection through which a person did something. Not when the system reacts to it.
CREATE FUNCTION kernel.current_connection() RETURNS uuid
LANGUAGE sql STABLE
AS $$
    SELECT CASE WHEN kernel.current_actor() LIKE 'user:%'
                THEN NULLIF(current_setting('app.connection_id', true), '')::uuid END
$$;
ALTER TABLE kernel.events ADD connection_id uuid DEFAULT kernel.current_connection();
