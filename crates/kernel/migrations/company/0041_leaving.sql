-- Records leave after a while: the contacts, and those of the objects that the tenant made, for
-- as long as it chose. See `retention/leaving.rs`. All of this is worked out from what the
-- tenant already has.

-- The last time that something happened about each record, besides a change of its own for those
-- whose date tells it.
CREATE TABLE kernel.activity (
    record_id uuid PRIMARY KEY,
    -- Its type.
    object    text NOT NULL,
    last_at   timestamptz NOT NULL,
    -- Someone asked to keep it longer: its time starts again from there, whatever it is
    -- counted from.
    kept_at   timestamptz
);
CREATE INDEX activity_object_idx ON kernel.activity (object);

-- Up to when it was worked out, for each type.
CREATE TABLE kernel.activity_read (
    object text PRIMARY KEY,
    upto   timestamptz NOT NULL
);

-- Those that leave if nothing happens, and since when it is told.
CREATE TABLE kernel.announced (
    record_id    uuid PRIMARY KEY,
    object       text NOT NULL,
    announced_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX announced_object_idx ON kernel.announced (object);
