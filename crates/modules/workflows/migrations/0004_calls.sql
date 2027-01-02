-- The outside services that a passage has called. Nothing can undo such a call: it is
-- only noted in the transaction of the passage, and made once this one is saved.
CREATE TABLE workflows.calls (
    -- The service receives it too: the same for each attempt.
    id          uuid PRIMARY KEY,
    instance_id uuid NOT NULL REFERENCES workflows.instances (id) ON DELETE CASCADE,
    -- The record that follows the workflow: its type, and its id. No key can lead to any
    -- type.
    object      text NOT NULL,
    record_id   uuid NOT NULL,
    -- Names of the workflow, of the step that has the action and of the service, in the
    -- words of that day: its history tells them.
    labels      jsonb NOT NULL,
    step        jsonb NOT NULL,
    moment      text NOT NULL,
    service     jsonb NOT NULL,
    asked_at    timestamptz NOT NULL,
    -- Why it failed, and since when for this reason. None once it went through.
    reason      jsonb,
    failed_at   timestamptz,
    done_at     timestamptz,
    -- In a test, nothing really left.
    example     boolean NOT NULL DEFAULT false
);
CREATE INDEX ON workflows.calls (record_id);
CREATE INDEX ON workflows.calls (instance_id);
SELECT kernel.track_table('workflows.calls', 'record_id');

-- Those that did not go through yet. What they send is only here: the history never has
-- it. Neither is it copied: a copy would call what waits in the production.
CREATE TABLE workflows.waiting_calls (
    call_id         uuid PRIMARY KEY REFERENCES workflows.calls (id) ON DELETE CASCADE,
    rank            bigint GENERATED ALWAYS AS IDENTITY,
    record_id       uuid NOT NULL,
    -- Full name of the service, and what it is given.
    service         text NOT NULL,
    context         jsonb NOT NULL,
    values          jsonb NOT NULL,
    -- The event of the passage.
    cause_id        uuid,
    attempts        int NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    -- After too many failures: until someone asks for it.
    set_aside_at    timestamptz,
    -- The program that is making it, until this time at most: if it stopped meanwhile,
    -- another one takes over.
    claim           uuid,
    claimed_until   timestamptz
);
CREATE INDEX ON workflows.waiting_calls (next_attempt_at) WHERE set_aside_at IS NULL;
CREATE INDEX ON workflows.waiting_calls (record_id, rank);
