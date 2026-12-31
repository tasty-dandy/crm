-- The records of a workflow, for the one that follows it: those that its actions made,
-- and those that people added there. A step can wait for them.
CREATE TABLE workflows.records (
    id          uuid PRIMARY KEY,
    instance_id uuid NOT NULL REFERENCES workflows.instances (id) ON DELETE CASCADE,
    -- One of them: its type, and its id. No key can lead to any type.
    object      text NOT NULL,
    record_id   uuid NOT NULL,
    added_at    timestamptz NOT NULL,
    UNIQUE (instance_id, record_id)
);
-- From a record that changes to what waits for it.
CREATE INDEX ON workflows.records (record_id);
SELECT kernel.track_table('workflows.records', 'record_id');

-- Those that the actions made before: only their events tell all of them.
INSERT INTO workflows.records (id, instance_id, object, record_id, added_at)
SELECT gen_random_uuid(), e.entity_id, made.type, made.id, min(e.occurred_at)
FROM kernel.events e
    JOIN workflows.instances i ON i.id = e.entity_id
    CROSS JOIN jsonb_to_recordset(e.related) made (type text, id uuid)
WHERE e.kind = 'workflow_instance.records_made'
GROUP BY e.entity_id, made.type, made.id;

SELECT kernel.guard_records('workflows.records');

-- What has a record advance by itself: a transition with neither event nor button. It
-- looks again when one of the records that it waits for changes, when the one that
-- follows the workflow does, and once this one comes to a step or has another record.
CREATE OR REPLACE FUNCTION workflows.wants(kind text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT EXISTS (
        SELECT FROM workflows.workflows w
        WHERE w.definition -> 'starts' @> jsonb_build_array(jsonb_build_object('event', kind))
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
