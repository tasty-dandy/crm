-- What an administrator prepared for the reports: some records of a type, and some columns.
-- It holds no data: it is one more table for the programs that read them.
CREATE TABLE feed.views (
    id      uuid PRIMARY KEY,
    -- Its name for the programs: "active_customers_brittany". Never changed.
    key     text NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- One version per language: {"fr": "Clients actifs en Bretagne"}.
    labels  jsonb NOT NULL,
    object  text NOT NULL,
    -- Key of the guard that its records meet. All of them without any.
    guard   text,
    -- Names of its columns: "size", or "parent_id__name" for one of a single linked record.
    columns text[] NOT NULL
);
SELECT kernel.track_table('feed.views');
SELECT kernel.guard_settings('feed.views');
