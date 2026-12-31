-- The workflows that a tenant makes in its modules. Settings only.
CREATE TABLE workflows.workflows (
    id         uuid PRIMARY KEY,
    -- Key of the module. The program checks it: another block has them.
    module     text NOT NULL,
    -- Never changes.
    key        text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- One version per language: {"fr": "Installation"}.
    labels     jsonb NOT NULL,
    -- Type of the records that follow it. Never changes.
    object     text NOT NULL,
    -- One more each time it changes: the records in progress keep theirs.
    version    int NOT NULL CHECK (version > 0),
    -- What starts it, and its steps. See the type Definition of the program.
    definition jsonb NOT NULL,
    UNIQUE (module, key)
);
SELECT kernel.track_table('workflows.workflows');
SELECT kernel.guard_settings('workflows.workflows');

-- The versions that at least one record followed, as they were then. They outlive
-- the workflow, and nothing changes them.
CREATE TABLE workflows.versions (
    id          uuid PRIMARY KEY,
    -- It may no longer exist.
    workflow_id uuid NOT NULL,
    number      int NOT NULL,
    module      text NOT NULL,
    key         text NOT NULL,
    labels      jsonb NOT NULL,
    object      text NOT NULL,
    definition  jsonb NOT NULL
);
CREATE INDEX ON workflows.versions (workflow_id, number);
SELECT kernel.make_append_only('workflows.versions');

-- A record that follows a workflow.
CREATE TABLE workflows.instances (
    id         uuid PRIMARY KEY,
    version_id uuid NOT NULL REFERENCES workflows.versions (id),
    -- The record: its type, and its id. No key can lead to any type.
    object     text NOT NULL,
    record_id  uuid NOT NULL,
    -- Key of the step where it is.
    step       text NOT NULL,
    -- The steps that it left, in order: [{"step", "entered_at", "left_at"}].
    passed     jsonb NOT NULL DEFAULT '[]',
    started_at timestamptz NOT NULL DEFAULT now(),
    entered_at timestamptz NOT NULL DEFAULT now(),
    -- Once at a step that leads nowhere.
    ended_at   timestamptz,
    -- What happened to it last, in the words of that day: its history tells it.
    last       jsonb NOT NULL
);
CREATE INDEX ON workflows.instances (record_id);
CREATE INDEX instances_open_idx ON workflows.instances (version_id) WHERE ended_at IS NULL;
SELECT kernel.track_table('workflows.instances', 'record_id');
SELECT kernel.guard_records('workflows.instances');

-- Whether an event can start a workflow, or have a record in progress advance. Asked
-- for each event: see kernel.listeners.
CREATE FUNCTION workflows.wants(kind text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT EXISTS (
        SELECT FROM workflows.workflows w
        WHERE w.definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', kind))
    ) OR EXISTS (
        SELECT FROM workflows.versions v
        WHERE EXISTS (SELECT FROM workflows.instances i
                      WHERE i.version_id = v.id AND i.ended_at IS NULL)
            AND v.definition -> 'steps' @> jsonb_build_array(jsonb_build_object(
                'transitions', jsonb_build_array(jsonb_build_object('event', kind))))
    )
$$;
