-- What a record will do by itself at the step where it is, each at its time: leave it, once
-- it expires. The agenda of the kernel has it done then, see kernel.reminders: its rule is
-- the id of the row. Nothing of this is there once the record leaves the step. Like the
-- agenda, it is not copied: what waits in the production is not for a copy to do.
CREATE TABLE workflows.timers (
    id          uuid PRIMARY KEY,
    instance_id uuid NOT NULL REFERENCES workflows.instances (id) ON DELETE CASCADE,
    due_at      timestamptz NOT NULL
);
CREATE INDEX ON workflows.timers (instance_id);

-- What fails at its time comes with no operation.
ALTER TABLE workflows.failures ALTER COLUMN operation_id DROP NOT NULL;

-- The same as before, and a record that is restored when its step can expire: this may have
-- been due meanwhile.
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
                OR (kind = v.object || '.restored'
                    AND jsonb_path_exists(v.definition, '$.steps[*].expiration'))
                OR EXISTS (
                    SELECT FROM jsonb_path_query(v.definition, '$.steps[*].transitions[*]') way
                    WHERE way ? 'records'
                        AND way ->> 'event' IS NULL AND way ->> 'button' IS NULL
                        AND split_part(kind, '.', 1)
                            IN (v.object, way -> 'records' ->> 'object', 'workflow_instance')))
    )
$$;
