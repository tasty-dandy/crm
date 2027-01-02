-- The files of the records. What they hold is on the disk of the server, never here. A record
-- only has their ids, in its fields: the row stays once the file is gone, to tell it.
CREATE TABLE kernel.files (
    id          uuid PRIMARY KEY,
    -- As whoever sent it called it. Never a path. Empty once they are anonymised.
    name        text NOT NULL,
    media_type  text NOT NULL,
    image       boolean NOT NULL,
    bytes       bigint NOT NULL,
    -- Of an image, as it is seen.
    width       integer,
    height      integer,
    -- It also has a small one.
    small       boolean NOT NULL DEFAULT false,
    -- The field that it was sent for, or that has it.
    field_id    uuid NOT NULL,
    -- The record that has it, or had it, and its row: another one in a linked table.
    object      text,
    record_id   uuid,
    row_id      uuid,
    uploaded_by text NOT NULL DEFAULT kernel.current_actor(),
    uploaded_at timestamptz NOT NULL DEFAULT now(),
    -- NULL as long as no record has it: it is soon erased.
    attached_at timestamptz,
    -- The change that gives it to the record waits for someone to accept it.
    waits       boolean NOT NULL DEFAULT false,
    -- It can be put back for thirty days.
    removed_at  timestamptz,
    -- What it held is gone for good.
    erased_at   timestamptz,
    CHECK ((object IS NULL) = (record_id IS NULL) AND (record_id IS NULL) = (row_id IS NULL)),
    CHECK (record_id IS NOT NULL OR (attached_at IS NULL AND NOT waits))
);
CREATE INDEX files_record_idx ON kernel.files (record_id);
CREATE INDEX files_row_idx ON kernel.files (row_id);
CREATE INDEX files_due_idx ON kernel.files (uploaded_at)
    WHERE erased_at IS NULL AND (removed_at IS NOT NULL OR attached_at IS NULL);
