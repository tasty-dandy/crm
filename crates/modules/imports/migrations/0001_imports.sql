-- How files fill an object of the tenant. Each environment has its own: not settings, so
-- neither versioned, nor locked, nor copied.
CREATE TABLE imports.imports (
    id          uuid PRIMARY KEY,
    -- In the address that programs send their files to. Never changes.
    key         text NOT NULL UNIQUE,
    name        text NOT NULL,
    -- Name of the type of record, e.g. `m_sales:product`.
    object      text NOT NULL,
    -- The one that is read, when a file has several.
    sheet       text,
    -- What becomes of a record that is already there.
    on_existing text NOT NULL CHECK (on_existing IN ('update', 'keep')),
    -- [{"name": "Référence", "field": "extended.reference", "clear": false, "format": null,
    --   "words": {}, "by": null}]
    columns     jsonb NOT NULL CHECK (jsonb_typeof(columns) = 'array'),
    version     int NOT NULL CHECK (version > 0),
    -- The last run that wrote records, and when one was undone.
    last_run    uuid,
    undone_at   timestamptz,
    archived_at timestamptz
);
SELECT kernel.track_table('imports.imports');

-- A file that was sent, and how far its rows are.
CREATE TABLE imports.runs (
    id            uuid PRIMARY KEY,
    import_id     uuid NOT NULL REFERENCES imports.imports (id),
    -- Nothing is written.
    trial         boolean NOT NULL,
    state         text NOT NULL
        CHECK (state IN ('running', 'done', 'stopped', 'undoing', 'undone')),
    -- Why it did not go on to the end, as in a refusal.
    stopped       jsonb,
    file          text NOT NULL,
    headers       text[] NOT NULL,
    -- Columns of the file that the import did not know.
    ignored       text[] NOT NULL,
    -- The import as it was: `sheet`, `on_existing`, `columns`, and its version.
    settings      jsonb NOT NULL,
    version       int NOT NULL,
    total         int NOT NULL,
    created       int NOT NULL DEFAULT 0,
    updated       int NOT NULL DEFAULT 0,
    unchanged     int NOT NULL DEFAULT 0,
    refused       int NOT NULL DEFAULT 0,
    archived      int NOT NULL DEFAULT 0,
    restored      int NOT NULL DEFAULT 0,
    kept          int NOT NULL DEFAULT 0,
    -- Who asked for it, then who undid it, with the connection that did it for them.
    actor         text NOT NULL,
    connection    uuid,
    undone_by     text,
    undone_with   uuid,
    -- The event that its records follow, then the one of its undoing.
    cause         uuid,
    undone_cause  uuid,
    at            timestamptz NOT NULL DEFAULT now(),
    ended_at      timestamptz,
    undone_at     timestamptz,
    -- The runs of a tenant go on in turn.
    worked_at     timestamptz NOT NULL DEFAULT now(),
    -- Until when what the rows held is kept. NULL once it is gone.
    keep_until    timestamptz
);
CREATE INDEX runs_import_idx ON imports.runs (import_id, at DESC);
CREATE INDEX runs_underway_idx ON imports.runs (worked_at) WHERE state IN ('running', 'undoing');
CREATE INDEX runs_kept_idx ON imports.runs (keep_until) WHERE keep_until IS NOT NULL;

CREATE TABLE imports.rows (
    run_id    uuid NOT NULL REFERENCES imports.runs (id) ON DELETE CASCADE,
    -- As the spreadsheet counts them: the titles are in the row 1.
    number    int NOT NULL,
    -- In the order of the headers. Emptied as soon as the row is written.
    cells     jsonb,
    state     text NOT NULL DEFAULT 'waiting' CHECK (state IN
        ('waiting', 'created', 'updated', 'unchanged', 'refused', 'abandoned')),
    -- [{"column": "Date", "refusal": {"reason": "not_a_date", "value": "31/02/2026"}}]
    problems  jsonb,
    record_id uuid,
    -- What the changed fields had, until the import runs again.
    before    jsonb,
    -- What became of the record when the run was undone, and why it was left.
    undone    text CHECK (undone IN ('archived', 'restored', 'kept')),
    left_as   jsonb,
    PRIMARY KEY (run_id, number)
);
CREATE INDEX rows_state_idx ON imports.rows (run_id, state, number);

-- What tells the rows of a file from each other, for each duplicate rule of the object.
CREATE TABLE imports.keys (
    run_id uuid NOT NULL REFERENCES imports.runs (id) ON DELETE CASCADE,
    rule   uuid NOT NULL,
    hash   bytea NOT NULL,
    number int NOT NULL,
    PRIMARY KEY (run_id, rule, hash)
);
