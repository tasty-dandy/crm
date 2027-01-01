-- Someone asks not to be recognised any more: their record stays, without anything that
-- tells who they are, and so does all that speaks of them. The history never changes,
-- but for that: the functions below are the only way, and they only empty values.
CREATE OR REPLACE FUNCTION kernel.refuse_change() RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND current_setting('app.anonymising', true) = 'on' THEN
        RETURN NULL;
    END IF;
    RAISE EXCEPTION '% is append-only', TG_TABLE_NAME;
END
$$;

-- The figures of a number, without what changes between « +33 6 12 34 56 78 » and
-- « 06.12.34.56.78 ». NULL if too few are left to tell someone.
CREATE FUNCTION kernel.phone_mark(phone text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT CASE WHEN length(digits) >= 6 THEN right(digits, 9) END
    FROM regexp_replace(phone, '\D', '', 'g') digits
$$;

-- Whether a text speaks of someone. `emails` are in small letters, and `phones` come from
-- kernel.phone_mark. `names` are only for what is known to be about them: others have the same.
CREATE FUNCTION kernel.names_someone(said text, emails text[], phones text[],
                                     names text[] DEFAULT '{}') RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT EXISTS (SELECT FROM unnest(emails) e
                   WHERE lower(said) ~ ('(^|[^a-z0-9._%+-])'
                       || regexp_replace(e, '([.^$*+?()\[\]{}|\\-])', '\\\1', 'g')
                       || '($|[^a-z0-9-])'))
        OR EXISTS (SELECT FROM unnest(phones) p
                   WHERE strpos(regexp_replace(said, '[^0-9]', '', 'g'), p) > 0)
        OR EXISTS (SELECT FROM unnest(names) n
                   WHERE lower(said) ~ ('(^|[^[:alnum:]])'
                       || regexp_replace(lower(n), '([.^$*+?()\[\]{}|\\-])', '\\\1', 'g')
                       || '($|[^[:alnum:]])'))
$$;

-- The same for anything in some JSON, the names of its fields included.
CREATE FUNCTION kernel.speaks_of(content jsonb, emails text[], phones text[]) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT EXISTS (
        SELECT FROM jsonb_path_query(content, 'strict $.**') v
        WHERE jsonb_typeof(v) IN ('string', 'number')
            AND kernel.names_someone(v #>> '{}', emails, phones))
        OR EXISTS (
        SELECT FROM jsonb_path_query(content, 'strict $.** ? (@.type() == "object").keyvalue().key') k
        WHERE kernel.names_someone(k #>> '{}', emails, phones))
$$;

-- This JSON without the values that speak of someone, nor the fields whose name does.
CREATE FUNCTION kernel.without_someone(content jsonb, emails text[], phones text[],
                                       names text[]) RETURNS jsonb
LANGUAGE plpgsql IMMUTABLE
AS $$
BEGIN
    RETURN CASE jsonb_typeof(content)
        WHEN 'object' THEN (
            SELECT COALESCE(jsonb_object_agg(key, kernel.without_someone(value, emails, phones, names)),
                            '{}')
            FROM jsonb_each(content) WHERE NOT kernel.names_someone(key, emails, phones, names))
        WHEN 'array' THEN (
            SELECT COALESCE(jsonb_agg(kernel.without_someone(value, emails, phones, names)
                                      ORDER BY rank), '[]')
            FROM jsonb_array_elements(content) WITH ORDINALITY one (value, rank))
        WHEN 'string' THEN
            CASE WHEN kernel.names_someone(content #>> '{}', emails, phones, names)
                THEN 'null' ELSE content END
        WHEN 'number' THEN
            CASE WHEN kernel.names_someone(content #>> '{}', emails, phones, names)
                THEN 'null' ELSE content END
        ELSE content
    END;
END
$$;

-- Empties the past of a record, or that of its rows in another table: `source` is the
-- table, and `place` its column that has the id of the record. Only the columns of `kept`
-- stay, and `instead` has what the others become, when it is not nothing.
CREATE FUNCTION kernel.empty_past(source text, place text, record uuid, kept text[],
                                  instead jsonb) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM set_config('app.anonymising', 'on', true);
    EXECUTE format(
        'UPDATE %s h SET data = (
             SELECT jsonb_object_agg(key, CASE
                 WHEN key = ANY ($2) OR value = ''null'' THEN value
                 ELSE COALESCE($3 -> key, ''null'') END)
             FROM jsonb_each(h.data))
         WHERE %s', (source || '_history')::regclass,
        CASE place WHEN 'id' THEN 'h.row_id = $1::uuid'
                   ELSE format('h.data ->> %L = $1', place) END)
        USING record::text, kept, instead;
    PERFORM set_config('app.anonymising', '', true);
END
$$;

-- Takes the values of these fields away from an event of the tenant: it stays, with its
-- date and its record. The names of what was chosen in a list go too.
CREATE FUNCTION kernel.empty_event(event uuid, emptied text[]) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM set_config('app.anonymising', 'on', true);
    UPDATE kernel.events SET payload = payload || jsonb_build_object(
        'values', (payload -> 'values') - emptied,
        'fields', (SELECT COALESCE(jsonb_agg(CASE WHEN field ->> 'key' = ANY (emptied)
                                             THEN field || '{"chosen": []}' ELSE field END
                                             ORDER BY rank), '[]')
                   FROM jsonb_array_elements(payload -> 'fields')
                       WITH ORDINALITY one (field, rank)))
    WHERE uid = event AND object_type = 'event';
    PERFORM set_config('app.anonymising', '', true);
END
$$;

-- Empties what a message received says of someone: what is at these places, `paths`, each
-- one a list of names, and all that speaks of the person. `own` are the fields of the CRM,
-- that are not touched. Nothing more will be done with the message: it says too little.
CREATE FUNCTION kernel.empty_message(event uuid, paths jsonb, own text[],
                                     emails text[], phones text[],
                                     names text[]) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    message kernel.incoming;
    held jsonb;
    place text[];
BEGIN
    SELECT * INTO message FROM kernel.incoming WHERE event_id = event FOR UPDATE;
    IF message.content IS NULL THEN
        RETURN;
    END IF;
    held := message.content;
    FOR place IN
        SELECT ARRAY(SELECT jsonb_array_elements_text(one)) FROM jsonb_array_elements(paths) one
    LOOP
        held := jsonb_set(held, place, 'null', false);
    END LOOP;
    held := kernel.without_someone(held - own, emails, phones, names)
        || (SELECT COALESCE(jsonb_object_agg(key, value), '{}') FROM jsonb_each(held)
            WHERE key = ANY (own));
    IF COALESCE((message.identifying ->> 'personal')::boolean, false)
       OR kernel.names_someone(held ->> '_external_id', emails, phones, names) THEN
        held := held - ARRAY['_external_id', '_external_id_full'];
    END IF;
    UPDATE kernel.incoming SET
        content = held,
        warnings = NULL,
        error = CASE WHEN kernel.names_someone(error ->> 'method', emails, phones, names)
                    THEN jsonb_set(error, '{method}', '""')
                    ELSE error #- '{failure,message}' END,
        identify_at = NULL, process_at = NULL, replay_at = NULL,
        taken_by = NULL, taken_until = NULL,
        abandoned_at = CASE WHEN error IS NOT NULL THEN COALESCE(abandoned_at, now()) END,
        abandoned_by = CASE WHEN error IS NOT NULL
                           THEN COALESCE(abandoned_by, kernel.current_actor()) END
    WHERE event_id = event;
END
$$;

-- A record that is anonymised never changes again, nor do its rows in other tables, whose
-- column that leads to it is the argument. Who is in charge of it can. Nothing stops the
-- changes of the settings, nor a backup that is put back.
CREATE FUNCTION kernel.refuse_anonymised() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    before jsonb := CASE WHEN TG_OP <> 'INSERT' THEN to_jsonb(OLD) END;
    after jsonb := CASE WHEN TG_OP <> 'DELETE' THEN to_jsonb(NEW) END;
    free text[] := ARRAY['assigned_user_id', 'version', 'updated_at'];
    refused boolean;
BEGIN
    IF COALESCE(kernel.current_actor(), 'migration') <> 'migration'
       AND COALESCE(current_setting('app.settings_version', true), '') = '' THEN
        IF TG_NARGS = 0 THEN
            refused := before ->> 'anonymised_at' IS NOT NULL
                AND after - free IS DISTINCT FROM before - free;
        ELSE
            EXECUTE format('SELECT EXISTS (SELECT FROM %s WHERE id = ANY ($1)
                                           AND anonymised_at IS NOT NULL)', TG_ARGV[0]::regclass)
                INTO refused
                USING ARRAY[(before ->> TG_ARGV[1])::uuid, (after ->> TG_ARGV[1])::uuid];
        END IF;
        IF refused THEN
            RAISE EXCEPTION 'this record is anonymised' USING ERRCODE = 'CRM04';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END
$$;

-- What a message led to, however far.
CREATE INDEX events_root_idx ON kernel.events (root_id) WHERE root_id IS NOT NULL;
