-- The tables that the tools for reports read are views in the schema « report », made by the
-- module « feed ». Each person has an account of their own in PostgreSQL to read them: these
-- functions say who it is and what they may see, as it is at this very moment.
--
-- All of them run as the owner of the database: whoever reads the views can read nothing
-- else. They only believe the account that opened the connection, that nothing changes
-- afterwards, and never a setting, that anyone can write.

-- The person whose account this is. NULL for any other account, and for that of another
-- database: it ends with a mark of the name of its own.
CREATE FUNCTION kernel.report_reader() RETURNS uuid
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
AS $$
    SELECT CASE WHEN session_user::text ~ '^crm_r_[0-9a-f]{32}_[0-9a-f]{16}$'
                     AND right(session_user::text, 16) = left(md5(current_database()::text), 16)
                THEN substr(session_user::text, 7, 32)::uuid END
$$;

-- Whether this person has a permission, by its name: as « role_of » reads it for the API.
CREATE FUNCTION kernel.reader_allows(permission text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
AS $$
    SELECT EXISTS (
        SELECT FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
             JOIN kernel.roles r ON r.id = p.role_id
        WHERE m.user_id = kernel.report_reader() AND m.active
            AND (r.is_admin OR permission = 'member'
                 OR (permission <> 'admin' AND permission = ANY (r.permissions))))
$$;

-- Whether nothing limits them to the records of some people with this permission.
CREATE FUNCTION kernel.reader_sees_all(permission text) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
AS $$
    SELECT EXISTS (
        SELECT FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
             JOIN kernel.roles r ON r.id = p.role_id
        WHERE m.user_id = kernel.report_reader() AND m.active
            AND (r.is_admin OR r.scopes ->> permission IS NULL))
$$;

-- Otherwise, the people whose records they see: as « Sight » reads it for the API.
CREATE FUNCTION kernel.reader_owners(permission text) RETURNS uuid[]
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp
AS $$
    SELECT CASE r.scopes ->> permission
               WHEN 'own' THEN ARRAY[m.user_id]
               WHEN 'team' THEN ARRAY(
                   SELECT o.user_id FROM kernel.profiles q
                       JOIN kernel.members o ON o.profile_id = q.id
                   WHERE o.user_id = m.user_id OR q.team_id = p.team_id)
           END
    FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
         JOIN kernel.roles r ON r.id = p.role_id
    WHERE m.user_id = kernel.report_reader() AND m.active
$$;

-- The same as before. Someone who reads the views is who their account says.
CREATE OR REPLACE FUNCTION kernel.current_people() RETURNS uuid[] LANGUAGE sql STABLE AS $$
    SELECT array_remove(ARRAY[m.user_id, p.team_id], NULL)
    FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
    WHERE m.user_id = CASE WHEN starts_with(session_user::text, 'crm_r_')
        THEN kernel.report_reader()
        ELSE substring(kernel.current_actor() FROM '^user:([0-9a-f-]{36})$')::uuid END
$$;

-- Takes the views away, for the tables to change: PostgreSQL refuses to take a column that a
-- view reads. They are made again at the end of the operation. Whoever is reading them is
-- sent away: nobody waits behind a long report to change a setting.
CREATE FUNCTION kernel.drop_reports() RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    IF to_regnamespace('report') IS NULL THEN
        RETURN;
    END IF;
    PERFORM pg_terminate_backend(a.pid)
    FROM pg_stat_activity a JOIN pg_roles r ON r.rolname = a.usename
    WHERE a.datname = current_database() AND starts_with(a.usename::text, 'crm_r_')
        AND pg_has_role(r.oid, 'USAGE')
        AND EXISTS (SELECT FROM pg_locks l JOIN pg_class c ON c.oid = l.relation
                    WHERE l.pid = a.pid AND l.database = a.datid
                        AND c.relnamespace = to_regnamespace('report'));
    SET LOCAL client_min_messages = warning;
    DROP SCHEMA report CASCADE;
    SET LOCAL client_min_messages TO DEFAULT;
END
$$;

-- The same as before, without the views.
CREATE OR REPLACE FUNCTION kernel.start_version(name text) RETURNS void
LANGUAGE sql
AS $$
    -- What goes and what replaces it are not checked until the end.
    SET CONSTRAINTS ALL DEFERRED;
    SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
           set_config('app.actor', COALESCE(kernel.current_actor(), 'system:settings'), true),
           set_config('app.settings_version', name, true),
           -- Rather fail than keep everyone waiting.
           set_config('lock_timeout', '3s', true);
    SELECT kernel.drop_reports();
$$;
