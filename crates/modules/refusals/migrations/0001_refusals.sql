-- What each company refuses to do to some of its records.
CREATE TABLE refusals.rules (
    id      uuid PRIMARY KEY,
    -- Type of record that it is about, e.g. "account".
    object  text NOT NULL,
    -- Made when it is added, and never changed.
    key     text NOT NULL CHECK (key ~ '^[a-z0-9_]+$'),
    -- One version per language: {"fr": "Client bloqué"}.
    labels  jsonb NOT NULL,
    -- create, edit, archive, restore, or button_ and the key of a widget.
    action  text NOT NULL,
    -- To edit: only these fields and linked tables. Any of them if there is none here.
    fields  text[] NOT NULL DEFAULT '{}',
    -- Key of the guard that refuses the records that meet it.
    guard   text NOT NULL,
    -- What people are told then, one version per language.
    message jsonb NOT NULL,
    -- The roles that can go on anyway, by saying why. Nobody if there is none here.
    roles   uuid[] NOT NULL DEFAULT '{}',
    UNIQUE (object, key)
);
SELECT kernel.track_table('refusals.rules');
-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('refusals.rules');

CREATE FUNCTION refusals.new_key(of_object text, name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'rule');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM refusals.rules r WHERE r.object = of_object AND r.key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;

-- Each time that someone went on in spite of a rule. It tells the rule as it was then.
CREATE TABLE refusals.overrides (
    id         uuid PRIMARY KEY,
    -- The record: its type, and its id. No key can lead to any type.
    object     text NOT NULL,
    record_id  uuid NOT NULL,
    rule_id    uuid NOT NULL,
    rule       text NOT NULL,
    labels     jsonb NOT NULL,
    action     text NOT NULL,
    -- What the person said. NULL once it spoke of someone who was anonymised.
    reason     text,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ON refusals.overrides (record_id);
SELECT kernel.track_table('refusals.overrides', 'record_id');
SELECT kernel.guard_records('refusals.overrides');
