-- What the services written in Rust gave, by action, for those that come after at the same
-- step. Gone once the record leaves it: no history has any of it.
CREATE TABLE workflows.results (
    instance_id uuid PRIMARY KEY REFERENCES workflows.instances (id) ON DELETE CASCADE,
    given       jsonb NOT NULL
);

-- The same as long as the run of an automation is in progress.
ALTER TABLE workflows.progress ADD COLUMN results jsonb NOT NULL DEFAULT '{}';

-- The service that was called, and its version.
ALTER TABLE workflows.passages ADD COLUMN computed jsonb;
