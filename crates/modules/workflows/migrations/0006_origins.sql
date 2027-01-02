-- The event of the tenant that had the record start, for as long as it follows the
-- workflow: the journal keeps the record that it was sent from, and its values. None for
-- another event. A copy of the tenant has no journal: nothing is there for this one.
ALTER TABLE workflows.instances ADD COLUMN event_id uuid;
-- The same for what could not be done, to try again.
ALTER TABLE workflows.failures ADD COLUMN event_id uuid;

-- An event of the tenant that a workflow starts with was sent, and nothing started. The
-- last one for a workflow and a record: the history of the record tells them all.
CREATE TABLE workflows.refusals (
    id          uuid PRIMARY KEY,
    -- It may no longer exist.
    workflow_id uuid NOT NULL,
    -- The record that the event was sent from: its type, and its id. No key can lead to
    -- any type. The workflow itself if it was sent from none.
    object      text NOT NULL,
    record_id   uuid NOT NULL,
    -- Name of the workflow, what happened and why nothing started, in the words of that
    -- day. No record is named there: not everyone sees it.
    labels      jsonb NOT NULL,
    by          jsonb NOT NULL,
    why         jsonb NOT NULL,
    refused_at  timestamptz NOT NULL,
    UNIQUE (workflow_id, object, record_id)
);
CREATE INDEX ON workflows.refusals (record_id);
SELECT kernel.track_table('workflows.refusals', 'record_id');
SELECT kernel.guard_records('workflows.refusals');
