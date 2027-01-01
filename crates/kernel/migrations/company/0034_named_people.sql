-- The person who asks, and their team: what a field that names people or teams can hold
-- for them. NULL for a program of the company, and for what the CRM does by itself.
CREATE FUNCTION kernel.current_people() RETURNS uuid[] LANGUAGE sql STABLE AS $$
    SELECT array_remove(ARRAY[m.user_id, p.team_id], NULL)
    FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
    WHERE m.user_id = substring(kernel.current_actor() FROM '^user:([0-9a-f-]{36})$')::uuid
$$;

-- The same as before, with the records that are open to whoever asks because a field names
-- them: none until a field does. The module that has the fields writes it again.
CREATE OR REPLACE FUNCTION kernel.allow_inner(target regclass) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    source text;
BEGIN
    SELECT n.nspname || '.' || c.relname INTO source
    FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace WHERE c.oid = target;
    EXECUTE format(
        'CREATE FUNCTION %s_inner(uuid) RETURNS jsonb LANGUAGE sql STABLE
            AS ''SELECT ''''{}''''::jsonb''', source);
    EXECUTE format(
        'CREATE OR REPLACE FUNCTION %s_open() RETURNS SETOF uuid LANGUAGE sql STABLE
            AS ''SELECT NULL::uuid WHERE false''', source);
    EXECUTE format('DROP TRIGGER track_change ON %s', target);
    EXECUTE format(
        'CREATE TRIGGER track_change AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION kernel.track_record()', target);
END
$$;

DO $$
DECLARE
    source text;
BEGIN
    FOR source IN
        SELECT n.nspname || '.' || left(p.proname, -length('_inner'))
        FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
        WHERE p.proname LIKE '%\_inner' AND n.nspname <> 'kernel'
            AND pg_get_function_identity_arguments(p.oid) = 'uuid'
    LOOP
        EXECUTE format(
            'CREATE FUNCTION %s_open() RETURNS SETOF uuid LANGUAGE sql STABLE
                AS ''SELECT NULL::uuid WHERE false''', source);
    END LOOP;
END
$$;
