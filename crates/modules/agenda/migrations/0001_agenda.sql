-- « 30 days before the end of the contract »: what sends an event of the tenant at a date
-- that its records have. Settings only.
CREATE TABLE agenda.rules (
    id            uuid PRIMARY KEY,
    -- Key of the module that brings the event, then that of the event. Neither ever
    -- changes. The program checks them, and the rest: other blocks have them.
    module        text NOT NULL,
    event         text NOT NULL,
    -- Type of the records, and their information with the date: `extended.ends_on`.
    object        text NOT NULL,
    field         text NOT NULL,
    -- What this one was called when the rule was saved, for the history.
    labels        jsonb NOT NULL,
    amount        int NOT NULL CHECK (amount BETWEEN 0 AND 3650),
    unit          text NOT NULL CHECK (unit IN ('day', 'week', 'month')),
    side          text NOT NULL CHECK (side IN ('before', 'after')),
    -- Of the day when it leaves, as the clocks show it.
    at            text NOT NULL CHECK (at ~ '^([01][0-9]|2[0-3]):[0-5][0-9]$'),
    -- Type of the record whose main address tells the time zone, and what leads there
    -- from the records. NULL for the time zone of the tenant, and for the record itself.
    timezone_of   text,
    timezone_link text CHECK (timezone_link IS NULL OR timezone_of IS NOT NULL),
    -- Key of the guard that the record must meet when it leaves.
    guard         text,
    -- For a date typed when it is already too late.
    when_past     text NOT NULL CHECK (when_past IN ('nothing', 'send')),
    -- What each field of the event is given, by key.
    values        jsonb NOT NULL,
    -- One more each time it is saved.
    version       int NOT NULL CHECK (version > 0)
);
SELECT kernel.track_table('agenda.rules');
SELECT kernel.guard_settings('agenda.rules');

-- What becomes of each record with a rule: worked out from both, never typed. What waits
-- to leave is in kernel.reminders.
CREATE TABLE agenda.departures (
    rule_id    uuid NOT NULL REFERENCES agenda.rules (id) ON DELETE CASCADE,
    object_id  uuid NOT NULL,
    -- The date of the record.
    day        date NOT NULL,
    -- When it leaves: as the clocks of the time zone show it, then for good.
    local_time timestamp NOT NULL,
    timezone   text NOT NULL,
    due_at     timestamptz NOT NULL,
    -- `planned`: waits. `past`: it was too late already. The others are over: `sent`,
    -- `unmet` if the record did not meet the guard, and `refused` by the event.
    state      text NOT NULL CHECK (state IN ('planned', 'past', 'sent', 'unmet', 'refused')),
    -- Of one that is `past`: someone had just typed the date.
    typed      boolean NOT NULL DEFAULT false,
    -- Why it is `refused`, as the errors of the API tell it.
    reason     jsonb,
    -- When the date changed last, once there was one.
    moved_at   timestamptz,
    PRIMARY KEY (rule_id, object_id)
);
CREATE INDEX departures_object_idx ON agenda.departures (object_id);
CREATE INDEX departures_due_idx ON agenda.departures (rule_id, state, due_at);

-- Nothing waits any more for what is gone, whatever took it away.
CREATE FUNCTION agenda.forget() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    DELETE FROM kernel.reminders r USING gone g
    WHERE r.rule_id = g.rule_id AND r.object_id = g.object_id;
    RETURN NULL;
END
$$;
CREATE TRIGGER forget AFTER DELETE ON agenda.departures
    REFERENCING OLD TABLE AS gone FOR EACH STATEMENT EXECUTE FUNCTION agenda.forget();

-- How far the records that were there before a rule, or before it changed, are done.
CREATE TABLE agenda.fills (
    rule_id uuid PRIMARY KEY REFERENCES agenda.rules (id) ON DELETE CASCADE,
    -- See agenda.basis.
    basis   text NOT NULL,
    -- The last record done, in the order of their ids.
    after   uuid,
    done    boolean NOT NULL
);

-- What goes away with its module or its object is archived with them.
CREATE FUNCTION agenda.is_live(module text, object text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT NOT schemas.is_archived('m_' || module || '.') AND NOT schemas.is_archived(object)
$$;

-- Changes with all that moves every departure of a rule at once. Settings that are applied
-- may bring records without a word about each one.
CREATE FUNCTION agenda.basis(rule agenda.rules) RETURNS text
LANGUAGE sql STABLE
AS $$
    SELECT md5(jsonb_build_array(
        rule.object, rule.field, rule.amount, rule.unit, rule.side, rule.at,
        rule.timezone_of, rule.timezone_link, agenda.is_live(rule.module, rule.object),
        (SELECT s.timezone FROM kernel.settings s),
        (SELECT max(e.id) FROM kernel.events e
         WHERE e.kind IN ('settings.applied', 'settings.restored')))::text)
$$;

-- Whether an event can move a departure: it is about a record with a date, or about one
-- that tells its time zone. Asked for each event: see kernel.listeners.
CREATE FUNCTION agenda.wants(kind text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT EXISTS (SELECT FROM agenda.rules r
                   WHERE split_part(kind, '.', 1) IN (r.object, r.timezone_of))
$$;
