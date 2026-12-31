-- The records that the workflow made for this one: {"<key of the action>": "<id>"}. The
-- actions that come next can use them.
ALTER TABLE workflows.instances ADD COLUMN made jsonb NOT NULL DEFAULT '{}';

-- An event had a record start or advance, and an action refused: nothing was done. One
-- for a workflow at most, until it goes through.
CREATE TABLE workflows.failures (
    id          uuid PRIMARY KEY,
    -- It may no longer exist.
    workflow_id uuid NOT NULL,
    -- None if it did not even start.
    instance_id uuid REFERENCES workflows.instances (id) ON DELETE CASCADE,
    -- The record: its type, and its id. No key can lead to any type.
    object      text NOT NULL,
    record_id   uuid NOT NULL,
    -- Name of the workflow, what happened and why it is refused, in the words of that
    -- day: its history tells it.
    labels      jsonb NOT NULL,
    by          jsonb NOT NULL,
    reason      jsonb NOT NULL,
    -- What the event was about: [{"type", "id"}]. To try again.
    about       jsonb NOT NULL,
    -- What the event came with: a step may wait for the change of a field.
    operation_id uuid NOT NULL,
    failed_at   timestamptz NOT NULL
);
CREATE INDEX ON workflows.failures (record_id);
CREATE INDEX ON workflows.failures (instance_id);
SELECT kernel.track_table('workflows.failures', 'record_id');
SELECT kernel.guard_records('workflows.failures');
