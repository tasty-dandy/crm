-- The versions of the automations that ran at least once, as they were then: one that is
-- running ends on its own. They outlive the automation, and nothing changes them.
CREATE TABLE workflows.automation_versions (
    id            uuid PRIMARY KEY,
    -- It may no longer exist.
    automation_id uuid NOT NULL,
    number        int NOT NULL,
    module        text NOT NULL,
    key           text NOT NULL,
    labels        jsonb NOT NULL,
    object        text NOT NULL,
    definition    jsonb NOT NULL
);
CREATE INDEX ON workflows.automation_versions (automation_id, number);
SELECT kernel.make_append_only('workflows.automation_versions');

-- An automation that was started on a record, once.
CREATE TABLE workflows.runs (
    id            uuid PRIMARY KEY,
    automation_id uuid NOT NULL,
    version_id    uuid NOT NULL REFERENCES workflows.automation_versions (id),
    -- The record: its type, and its id. No key can lead to any type.
    object        text NOT NULL,
    record_id     uuid NOT NULL,
    -- Name of the automation and what started it, in the words of that day: the history
    -- of the record tells them.
    labels        jsonb NOT NULL,
    by            jsonb NOT NULL,
    -- What the event was about: [{"type", "id"}]. Its boxes can use them.
    about         jsonb NOT NULL,
    -- The event that started it. None if a service did. Handed twice, it starts nothing
    -- more.
    event_id      uuid,
    -- The record that each box made last: {"<key of the box>": "<id>"}.
    made          jsonb NOT NULL DEFAULT '{}',
    started_at    timestamptz NOT NULL,
    ended_at      timestamptz,
    -- `done`: all its ways came to an end. `failed`: a box failed, and nothing was
    -- foreseen for that. `stopped`: someone, or the CRM, stopped it.
    outcome       text CHECK (outcome IN ('done', 'failed', 'stopped')),
    -- Why, unless it is done. None if someone stopped it.
    reason        jsonb,
    CHECK ((ended_at IS NULL) = (outcome IS NULL)),
    UNIQUE (automation_id, record_id, event_id)
);
CREATE INDEX ON workflows.runs (record_id, id);
CREATE INDEX runs_open_idx ON workflows.runs (version_id) WHERE ended_at IS NULL;
SELECT kernel.track_table('workflows.runs', 'record_id');
SELECT kernel.guard_records('workflows.runs');

-- Each time that a box is done, in order: the page of the record shows them. No event tells
-- them, so that the history of the company only has what starts and what ends.
CREATE TABLE workflows.passages (
    id         uuid PRIMARY KEY,
    run_id     uuid NOT NULL REFERENCES workflows.runs (id) ON DELETE CASCADE,
    -- From 1, in the run.
    rank       int NOT NULL,
    -- Key of the box, and how many times it was done, this one included.
    box        text NOT NULL,
    turn       int NOT NULL,
    -- Name of the service, in the words of that day.
    service    jsonb NOT NULL,
    asked_at   timestamptz NOT NULL,
    -- When a wait is over. What is expected later is here, and its record and its
    -- automation are those of the run; kernel.reminders has it too, with the id of this passage as
    -- its rule.
    due_at     timestamptz,
    ended_at   timestamptz,
    outcome    text CHECK (outcome IN ('succeeded', 'failed', 'stopped')),
    -- Why it failed, as the errors of the API tell it, and the field that was refused.
    -- Neither tells what was sent.
    reason     jsonb,
    field      jsonb,
    -- The record that it made, the event that it sent or the automation that it started.
    made       jsonb,
    sent       jsonb,
    launched   jsonb,
    -- In a test, nothing really left.
    example    boolean NOT NULL DEFAULT false,
    -- An outside service receives it: the same one as long as the box did not succeed.
    call_key   uuid NOT NULL,
    CHECK ((ended_at IS NULL) = (outcome IS NULL)),
    UNIQUE (run_id, rank)
);
CREATE INDEX passages_due_idx ON workflows.passages (due_at)
    WHERE due_at IS NOT NULL AND ended_at IS NULL;

-- How many times each way back was taken, as long as a run is in progress.
CREATE TABLE workflows.progress (
    run_id uuid PRIMARY KEY REFERENCES workflows.runs (id) ON DELETE CASCADE,
    taken  jsonb NOT NULL
);

-- What is left to do of the runs in progress, a row for each passage that is not over. What
-- a call sends is only here: the history never has it. Neither is it copied: a copy would
-- do again what waits in the production.
CREATE TABLE workflows.pending (
    passage_id      uuid PRIMARY KEY REFERENCES workflows.passages (id) ON DELETE CASCADE,
    run_id          uuid NOT NULL REFERENCES workflows.runs (id) ON DELETE CASCADE,
    rank            bigint GENERATED ALWAYS AS IDENTITY,
    -- `begin`: do the box. `call`: an outside service has to be called. `wait`: the agenda
    -- says when. `answer`: how it went is known, and the run goes on.
    todo            text NOT NULL DEFAULT 'begin'
                    CHECK (todo IN ('begin', 'call', 'wait', 'answer')),
    -- The event that it comes from. None after a wait: a chain starts again there.
    cause_id        uuid,
    -- What went wrong in the program, and will be tried again.
    attempts        int NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    service         text,
    context         jsonb,
    values          jsonb,
    -- The program that makes the call, until this time at most. If it stopped meanwhile,
    -- nobody knows whether the call went through: it is not made again.
    claim           uuid,
    claimed_until   timestamptz,
    answer          jsonb
);
CREATE INDEX ON workflows.pending (run_id);
CREATE INDEX ON workflows.pending (next_attempt_at);

-- An event also starts automations. One in progress listens to nothing.
CREATE OR REPLACE FUNCTION workflows.wants(kind text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT EXISTS (
        SELECT FROM workflows.workflows w
        WHERE w.definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', kind))
    ) OR EXISTS (
        SELECT FROM workflows.automations a
        WHERE a.definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', kind))
    ) OR EXISTS (
        SELECT FROM workflows.versions v
        WHERE EXISTS (SELECT FROM workflows.instances i
                      WHERE i.version_id = v.id AND i.ended_at IS NULL)
            AND (v.definition -> 'steps' @> jsonb_build_array(jsonb_build_object(
                    'transitions', jsonb_build_array(jsonb_build_object('event', kind))))
                OR EXISTS (
                    SELECT FROM jsonb_path_query(v.definition, '$.steps[*].transitions[*]') way
                    WHERE way ? 'records'
                        AND way ->> 'event' IS NULL AND way ->> 'button' IS NULL
                        AND split_part(kind, '.', 1)
                            IN (v.object, way -> 'records' ->> 'object', 'workflow_instance')))
    )
$$;
