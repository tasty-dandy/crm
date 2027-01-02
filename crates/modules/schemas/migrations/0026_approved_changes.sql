-- Some fields, such as an IBAN, only change once someone else accepts it. Meanwhile the record
-- keeps what it has, and whatever reads it reads that.
ALTER TABLE schemas.fields
    ADD COLUMN needs_approval boolean NOT NULL DEFAULT false,
    -- The roles that can accept a change. An administrator always can. Never the one who asked.
    ADD COLUMN approvers uuid[] NOT NULL DEFAULT '{}',
    ADD CONSTRAINT fields_approval_check CHECK (NOT needs_approval OR column_name IS NOT NULL);

-- Each change that waits, or waited. It never says the values: the history of a record does
-- once they are accepted.
CREATE TABLE schemas.change_requests (
    id            uuid PRIMARY KEY,
    -- The record: its type, and its id. No key can lead to any type.
    object        text NOT NULL,
    record_id     uuid NOT NULL,
    -- Name of its table in the schemas, or of a linked one, and the row that changes there.
    target        text NOT NULL,
    row_id        uuid NOT NULL,
    -- Names of the fields then, all together: « IBAN, Holder ».
    labels        jsonb NOT NULL,
    -- Who asked, as the events tell it, and the person behind: what a workflow does because of
    -- someone, they did.
    actor         text NOT NULL DEFAULT kernel.current_actor(),
    connection_id uuid DEFAULT kernel.current_connection(),
    author        uuid,
    state         text NOT NULL DEFAULT 'waiting' CHECK (state IN
        ('waiting', 'accepted', 'refused', 'withdrawn', 'cancelled', 'replaced')),
    -- Why it was refused. NULL once it spoke of someone who was anonymised.
    reason        text,
    -- Accepted by its author, the only user of the company that day.
    alone         boolean NOT NULL DEFAULT false,
    created_at    timestamptz NOT NULL DEFAULT now(),
    decided_by    text,
    decided_at    timestamptz
);
CREATE INDEX ON schemas.change_requests (record_id);
CREATE INDEX ON schemas.change_requests (created_at) WHERE state = 'waiting';
SELECT kernel.track_table('schemas.change_requests', 'record_id');
SELECT kernel.guard_records('schemas.change_requests');

-- What the waiting ones would write. Not in any history, and gone once it is decided.
CREATE TABLE schemas.proposed_values (
    request_id uuid NOT NULL REFERENCES schemas.change_requests (id),
    row_id     uuid NOT NULL,
    field_id   uuid NOT NULL,
    -- As it was then: a field that gets another type has another one, and nothing is left to
    -- accept.
    column_name text NOT NULL,
    -- null to empty the field.
    value      jsonb NOT NULL,
    PRIMARY KEY (request_id, field_id),
    UNIQUE (row_id, field_id)
);
