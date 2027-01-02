-- The files that people put on records: what is on the disk, whatever the databases say.
-- No transaction covers both: what differs is put right later. See `files` of the kernel.
CREATE TABLE system.files (
    id        uuid NOT NULL,
    -- NULL for those that come with a module of a tenant: every environment reads them.
    tenant_id uuid,
    -- The production whose environments read one that comes with a module.
    shared_by uuid,
    bytes     bigint NOT NULL,
    -- What is told of one that comes with a module. The others are told by their tenant.
    told      jsonb,
    made_at   timestamptz NOT NULL DEFAULT now(),
    -- Since when its tenant says nothing of it: it went back to a backup, for instance.
    lost_at   timestamptz,
    -- It is among the backups of the machine.
    saved_at  timestamptz,
    -- The second place that has it. See system.backup_storage.
    sent_to   uuid,
    -- It is to go from everywhere. The row goes last.
    erased_at timestamptz,
    UNIQUE NULLS NOT DISTINCT (tenant_id, id),
    CHECK ((tenant_id IS NULL) = (told IS NOT NULL)),
    CHECK ((told IS NULL) = (shared_by IS NULL))
);
CREATE INDEX files_erased_idx ON system.files (erased_at) WHERE erased_at IS NOT NULL;
CREATE INDEX files_unsaved_idx ON system.files (tenant_id) WHERE saved_at IS NULL;

-- A row once the folder of the files served: if it is empty then, its disk is missing.
CREATE TABLE system.files_folder (
    single  boolean PRIMARY KEY DEFAULT true CHECK (single),
    made_at timestamptz NOT NULL DEFAULT now()
);
