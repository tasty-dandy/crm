-- Since when a record is at its step: unlike entered_at, following another version of its
-- workflow changes nothing if it stays at the same step.
ALTER TABLE workflows.instances ADD COLUMN arrived_at timestamptz NOT NULL DEFAULT now();
-- When it was told that it is there for longer than what is normal. Once for each time that
-- it comes to a step.
ALTER TABLE workflows.instances ADD COLUMN late_at timestamptz;

-- Two stays that follow each other at the same step in two versions are a single one. Nobody
-- changed these records: their history says nothing of it.
ALTER TABLE workflows.instances DISABLE TRIGGER USER;
UPDATE workflows.instances i SET arrived_at = coalesce((
    WITH stays AS (
        SELECT p.rank, p.stay ->> 'step' AS step, (p.stay ->> 'entered_at')::timestamptz AS entered,
               coalesce((p.stay ->> 'version')::uuid, i.version_id) AS version
        FROM jsonb_array_elements(i.passed) WITH ORDINALITY p (stay, rank)
        UNION ALL
        SELECT jsonb_array_length(i.passed) + 1, i.step, i.entered_at, i.version_id
    ), told AS (
        SELECT rank, entered,
               lag(step) OVER there = step AND lag(version) OVER there <> version AS goes_on
        FROM stays WINDOW there AS (ORDER BY rank)
    )
    SELECT entered FROM told WHERE goes_on IS NOT TRUE ORDER BY rank DESC LIMIT 1
), i.entered_at);
ALTER TABLE workflows.instances ENABLE TRIGGER USER;

-- What is looked for all the time: those that stay somewhere for too long.
CREATE INDEX instances_late_idx ON workflows.instances (object, step, arrived_at)
    WHERE ended_at IS NULL AND late_at IS NULL;
