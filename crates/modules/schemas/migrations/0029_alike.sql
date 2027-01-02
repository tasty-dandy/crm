-- A rule can also look for records that are only alike: then it tells people, and refuses
-- nothing. By field of the rule: {"name": {"level": "normal", "ignored": "accounts.legal_forms"}}.
-- The others have to be the same.
ALTER TABLE schemas.duplicate_rules
    ADD COLUMN alike jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(alike) = 'object');

-- What such a rule looks at, kept by schemas.look_for_alike. `looks` has what the table needs:
-- {"loose": true, "owner": "account_id" or null, "same": [columns],
--  "alike": [{"column", "level", "ignored"}]}.
CREATE TABLE schemas.alike_rules (
    rule       uuid PRIMARY KEY,
    table_name text NOT NULL,
    looks      jsonb NOT NULL
);

-- Each text that it compares, as it is compared. Like schemas.compared, it can be made again.
CREATE TABLE schemas.alike (
    rule    uuid NOT NULL,
    record  uuid NOT NULL,
    -- Among the texts of the rule.
    rank    int NOT NULL,
    -- The record that the row belongs to, or itself.
    owner   uuid NOT NULL,
    -- Of the fields that have to be the same. Empty if there is none.
    same    bytea NOT NULL,
    -- The ways to write it, the first one being as it is. Two of them that are near are alike.
    wholes  text[] NOT NULL,
    -- Without one of its small words: near one that has all of its own.
    cut     text[] NOT NULL,
    keys    bigint[] NOT NULL,
    -- When its values last changed, and who did it: to tell them before it is saved. None
    -- when the rule came after them.
    written timestamptz,
    writer  text,
    PRIMARY KEY (rule, record, rank)
);
CREATE INDEX ON schemas.alike USING gin (keys) WITH (fastupdate = off);
CREATE INDEX ON schemas.alike (record);
CREATE INDEX ON schemas.alike (written);

-- The words of a text, without capitals, accents nor punctuation.
CREATE FUNCTION schemas.plain_words(value text) RETURNS text
LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
AS $$
DECLARE
    words text := schemas.plain_label(left(value, 400));
BEGIN
    words := replace(replace(replace(words, 'œ', 'oe'), 'æ', 'ae'), 'ß', 'ss');
    -- « S.A.R.L. » is a word.
    words := regexp_replace(words, '\m([a-z])\.(?=[a-z]\M)', '\1', 'g');
    RETURN btrim(regexp_replace(words,
        '[\u0001-\u002f\u003a-\u0040\u005b-\u0060\u007b-\u00bf\u00d7\u00f7\u2000-\u206f\u20a0-\u20cf\u3000-\u303f]+',
        ' ', 'g'));
END
$$;

-- The same without some of them. A text that only has words to ignore keeps them.
CREATE FUNCTION schemas.without_words(words text, ignored text[]) RETURNS text
LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
AS $$
DECLARE
    left_out text := ' ' || words || ' ';
    one text;
BEGIN
    FOREACH one IN ARRAY ignored LOOP
        left_out := replace(left_out, ' ' || one || ' ', ' ');
    END LOOP;
    RETURN COALESCE(NULLIF(btrim(left_out), ''), words);
END
$$;

-- The words of a list, in every language, as they are compared. The longest first.
CREATE FUNCTION schemas.words_to_ignore(of_list text) RETURNS text[]
LANGUAGE sql STABLE
AS $$
    SELECT COALESCE(array_agg(word ORDER BY length(word) DESC, word), '{}')
    FROM (SELECT DISTINCT schemas.plain_words(name.value) AS word
          FROM schemas.list_values v, jsonb_each_text(v.labels) name
          WHERE v.list = of_list AND v.archived_at IS NULL) w
    WHERE word <> ''
$$;

-- What `looks` says, with the words themselves in place of each list.
CREATE FUNCTION schemas.with_words(looks jsonb) RETURNS jsonb
LANGUAGE sql STABLE
AS $$
    SELECT jsonb_set(looks, '{alike}', (
        SELECT jsonb_agg(one || jsonb_build_object('ignored',
            to_jsonb(schemas.words_to_ignore(one ->> 'ignored'))) ORDER BY rank)
        FROM jsonb_array_elements(looks -> 'alike') WITH ORDINALITY a (one, rank)))
$$;

-- The ways to write a text, for a level.
-- strict: as it is.
-- normal: also without the words that only link others, and without one small word.
-- flexible: also with its words in any order, singular or plural.
CREATE FUNCTION schemas.ways_to_write(words text, level text, OUT wholes text[], OUT cut text[])
LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
AS $$
DECLARE
    linking constant text[] := '{a,al,am,an,and,au,aux,d,da,das,de,del,dem,den,der,des,di,die,du,e,el,en,et,for,gli,i,il,im,in,l,la,las,le,les,lo,los,o,of,the,u,un,und,une,von,y,zu,zum,zur}';
    compact text := left(replace(words, ' ', ''), 200);
    kept text[];
    way text[];
    small int := 0;
    rank int;
BEGIN
    wholes := ARRAY[compact];
    cut := '{}';
    IF length(compact) <= 2 OR level = 'strict' THEN
        RETURN;
    END IF;
    SELECT COALESCE(array_agg(word ORDER BY place), '{}') INTO kept
    FROM unnest(string_to_array(words, ' ')) WITH ORDINALITY w (word, place)
    WHERE word <> ALL (linking);
    FOR rank IN 0 .. cardinality(kept) LOOP
        IF rank = 0 THEN
            way := kept;
        ELSIF small < 6 AND kept[rank] ~ '^[^0-9]{1,3}$' THEN
            small := small + 1;
            way := kept[:rank - 1] || kept[rank + 1:];
        ELSE
            CONTINUE;
        END IF;
        FOR compact IN
            SELECT left(array_to_string(way, ''), 200)
            UNION
            SELECT left(string_agg(word, '' ORDER BY word COLLATE "C"), 200) FROM (
                SELECT CASE WHEN length(w) > 3 THEN regexp_replace(w, '[sx]$', '') ELSE w END
                FROM unnest(way) w) words (word)
            WHERE level = 'flexible'
        LOOP
            IF length(compact) <= 2 OR compact = ANY (wholes || cut) THEN
                CONTINUE;
            ELSIF rank = 0 THEN
                wholes := wholes || compact;
            ELSE
                cut := cut || compact;
            END IF;
        END LOOP;
    END LOOP;
END
$$;

-- Whether two texts are the same but for a letter: another one, one more, or two of them the
-- other way round. Never a figure: « Site 1 » is not « Site 2 ».
CREATE FUNCTION schemas.is_near(a text, b text) RETURNS boolean
LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
AS $$
DECLARE
    la int := length(a);
    lb int := length(b);
    low int := 0;
    high int := least(la, lb);
    middle int;
BEGIN
    IF a = b THEN
        RETURN true;
    ELSIF high <= 2 OR abs(la - lb) > 1
        OR regexp_replace(a, '[^0-9]', '', 'g') <> regexp_replace(b, '[^0-9]', '', 'g')
    THEN
        RETURN false;
    END IF;
    -- How many letters they start with in common.
    WHILE low < high LOOP
        middle := (low + high + 1) / 2;
        IF left(a, middle) = left(b, middle) THEN
            low := middle;
        ELSE
            high := middle - 1;
        END IF;
    END LOOP;
    IF la = lb THEN
        RETURN substr(a, low + 2) = substr(b, low + 2)
            OR (substr(a, low + 1, 2) = reverse(substr(b, low + 1, 2))
                AND substr(a, low + 3) = substr(b, low + 3));
    ELSIF la > lb THEN
        RETURN substr(a, low + 2) = substr(b, low + 1);
    END IF;
    RETURN substr(b, low + 2) = substr(a, low + 1);
END
$$;

-- How near two texts are: 0 when they are the same, more when they are less alike, and NULL
-- when they are not.
CREATE FUNCTION schemas.how_near(a_wholes text[], a_cut text[], b_wholes text[], b_cut text[])
RETURNS int
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$
    SELECT CASE
        WHEN a_wholes[1] = b_wholes[1] THEN 0
        WHEN schemas.is_near(a_wholes[1], b_wholes[1]) THEN 1
        WHEN a_wholes && b_wholes THEN 2
        WHEN EXISTS (SELECT FROM unnest(a_wholes) a, unnest(b_wholes) b
                     WHERE schemas.is_near(a, b)) THEN 3
        WHEN EXISTS (SELECT FROM unnest(a_wholes) a, unnest(b_cut) b
                     WHERE schemas.is_near(a, b))
          OR EXISTS (SELECT FROM unnest(a_cut) a, unnest(b_wholes) b
                     WHERE schemas.is_near(a, b)) THEN 4
    END
$$;

-- What finds a text among the others: a letter that differs is in one half of it, and the
-- other half is the same. `salt`: the rule, and what has to be the same.
CREATE FUNCTION schemas.keys_of(salt text, wholes text[], cut text[]) RETURNS bigint[]
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$
    SELECT array_agg(DISTINCT hashtextextended(concat_ws('|', salt, kind, length(way), half), 0))
    FROM (SELECT 'w' AS kind, way FROM unnest(wholes) way
          UNION ALL SELECT 'c', way FROM unnest(cut) way) w,
         LATERAL (SELECT regexp_replace(way, '[^0-9]', '', 'g') AS figures) f,
         LATERAL unnest(CASE WHEN length(way) <= 2 THEN ARRAY[way] ELSE ARRAY[
             'start|' || figures || '|' || left(way, length(way) / 2),
             'end|' || figures || '|' || right(way, length(way) - length(way) / 2)] END) half
$$;

-- The keys of all that can be near a text.
CREATE FUNCTION schemas.keys_near(salt text, wholes text[], cut text[]) RETURNS bigint[]
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$
    SELECT array_agg(DISTINCT hashtextextended(concat_ws('|', salt, kind, size, half), 0))
    FROM (SELECT kind, way, length(way) AS long
          FROM unnest(wholes) way, unnest('{w,c}'::text[]) kind
          UNION ALL SELECT 'w', way, length(way) FROM unnest(cut) way) w,
         LATERAL (SELECT regexp_replace(way, '[^0-9]', '', 'g') AS figures) f,
         LATERAL (
             SELECT long AS size, way AS half WHERE long <= 2
             UNION ALL
             SELECT size, half FROM generate_series(greatest(long - 1, 3), long + 1) size,
                 unnest(ARRAY[
                     'start|' || figures || '|' || left(way, size / 2),
                     'end|' || figures || '|' || right(way, size - size / 2)]) half
             WHERE long > 2
             UNION ALL
             -- The two letters in the middle the other way round.
             SELECT long, 'start|' || figures || '|' || left(way, long / 2 - 1)
                 || substr(way, long / 2 + 1, 1) WHERE long > 2
         ) n
$$;

-- What a rule compares in a row. `looks` has its words: see schemas.with_words. Nothing if a
-- value is missing.
CREATE FUNCTION schemas.looked_at(row_data jsonb, looks jsonb)
RETURNS TABLE (rank int, same bytea, wholes text[], cut text[])
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    alike constant jsonb := looks -> 'alike';
    words text[] := '{}';
    plain text;
BEGIN
    same := '';
    IF jsonb_array_length(looks -> 'same') > 0 THEN
        same := schemas.compared_hash(row_data, (looks ->> 'loose')::boolean,
            ARRAY(SELECT jsonb_array_elements_text(looks -> 'same')));
        IF same IS NULL THEN
            RETURN;
        END IF;
    END IF;
    FOR place IN 0 .. jsonb_array_length(alike) - 1 LOOP
        plain := schemas.plain_words(row_data ->> (alike -> place ->> 'column'));
        IF COALESCE(plain, '') = '' THEN
            RETURN;
        END IF;
        words := words || plain;
    END LOOP;
    FOR place IN 1 .. cardinality(words) LOOP
        rank := place;
        SELECT w.wholes, w.cut INTO wholes, cut
        FROM schemas.ways_to_write(
            schemas.without_words(words[place],
                ARRAY(SELECT jsonb_array_elements_text(alike -> (place - 1) -> 'ignored'))),
            alike -> (place - 1) ->> 'level') w;
        RETURN NEXT;
    END LOOP;
END
$$;

CREATE FUNCTION schemas.salt_of(rule uuid, rank int, same bytea) RETURNS text
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$ SELECT concat_ws('|', rule, rank, encode(same, 'hex')) $$;

-- The columns that a rule compares, and the one that leads to the record of the row.
CREATE FUNCTION schemas.columns_looked_at(row_data jsonb, looks jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE
AS $$
    SELECT jsonb_agg(row_data -> name ORDER BY name) FROM (
        SELECT jsonb_array_elements_text(looks -> 'same')
        UNION SELECT one ->> 'column' FROM jsonb_array_elements(looks -> 'alike') one
        UNION SELECT looks ->> 'owner' WHERE looks ->> 'owner' IS NOT NULL) c (name)
$$;

-- Argument: the rule.
CREATE FUNCTION schemas.note_alike() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    looking uuid := TG_ARGV[0];
    its jsonb;
    row_data jsonb;
BEGIN
    IF TG_OP = 'DELETE' THEN
        DELETE FROM schemas.alike WHERE rule = looking AND record = OLD.id;
        RETURN NULL;
    END IF;
    SELECT looks INTO its FROM schemas.alike_rules WHERE rule = looking;
    row_data := to_jsonb(NEW);
    IF TG_OP = 'UPDATE' THEN
        -- Most changes are about something else.
        IF schemas.columns_looked_at(to_jsonb(OLD), its)
            = schemas.columns_looked_at(row_data, its)
        THEN
            RETURN NULL;
        END IF;
        DELETE FROM schemas.alike WHERE rule = looking AND record = NEW.id;
    END IF;
    INSERT INTO schemas.alike
        (rule, record, rank, owner, same, wholes, cut, keys, written, writer)
    SELECT looking, NEW.id, l.rank,
        COALESCE((row_data ->> (its ->> 'owner'))::uuid, NEW.id), l.same, l.wholes, l.cut,
        schemas.keys_of(schemas.salt_of(looking, l.rank, l.same), l.wholes, l.cut),
        now(), current_setting('app.actor', true)
    FROM schemas.looked_at(row_data, schemas.with_words(its)) l;
    RETURN NULL;
END
$$;

-- The rule starts to look at these rows. Those of the tables linked to an object have its id in
-- `owner`. The files of the versions of the settings call this: it must go on working.
CREATE FUNCTION schemas.look_for_alike(looking uuid, rows regclass, its jsonb) RETURNS void
LANGUAGE plpgsql
AS $$
BEGIN
    INSERT INTO schemas.alike_rules VALUES (looking, rows::text, its);
    EXECUTE format(
        'CREATE TRIGGER %I AFTER INSERT OR UPDATE OR DELETE ON %s
            FOR EACH ROW EXECUTE FUNCTION schemas.note_alike(%L)',
        'compare_' || replace(looking::text, '-', ''), rows, looking);
    EXECUTE format(
        'INSERT INTO schemas.alike (rule, record, rank, owner, same, wholes, cut, keys)
         SELECT $1, r.id, l.rank, COALESCE((r.data ->> ($2 ->> ''owner''))::uuid, r.id),
             l.same, l.wholes, l.cut,
             schemas.keys_of(schemas.salt_of($1, l.rank, l.same), l.wholes, l.cut)
         FROM (SELECT id, to_jsonb(t) AS data FROM %s t) r,
              LATERAL schemas.looked_at(r.data, $2) l', rows)
        USING looking, schemas.with_words(its);
END
$$;

CREATE OR REPLACE FUNCTION schemas.stop_comparing(gone uuid) RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    made record;
BEGIN
    FOR made IN
        SELECT tgname, tgrelid::regclass AS of_table FROM pg_trigger
        WHERE tgname = 'compare_' || replace(gone::text, '-', '')
    LOOP
        EXECUTE format('DROP TRIGGER %I ON %s', made.tgname, made.of_table);
    END LOOP;
    DELETE FROM schemas.compared WHERE rule = gone;
    DELETE FROM schemas.alike WHERE rule = gone;
    DELETE FROM schemas.alike_rules WHERE rule = gone;
END
$$;

-- The words of a list change: the texts that have them are compared another way.
CREATE FUNCTION schemas.words_changed() RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    its record;
    changed text[];
BEGIN
    FOR its IN
        SELECT r.rule, r.table_name, schemas.with_words(r.looks) AS looks,
            array_agg(one ->> 'column') AS columns
        FROM schemas.alike_rules r, jsonb_array_elements(r.looks -> 'alike') one
        WHERE one ->> 'ignored' IN (OLD.list, NEW.list)
        GROUP BY r.rule
    LOOP
        changed := ARRAY(
            SELECT DISTINCT schemas.plain_words(value)
            FROM (SELECT * FROM jsonb_each_text(OLD.labels)
                  UNION ALL SELECT * FROM jsonb_each_text(NEW.labels)) l);
        EXECUTE format(
            'UPDATE schemas.alike a SET wholes = l.wholes, cut = l.cut,
                 keys = schemas.keys_of(schemas.salt_of(a.rule, a.rank, a.same), l.wholes, l.cut)
             FROM (SELECT id, to_jsonb(t) AS data FROM %s t) r,
                  LATERAL schemas.looked_at(r.data, $2) l
             WHERE a.rule = $1 AND a.record = r.id AND a.rank = l.rank
                 AND EXISTS (
                     SELECT FROM unnest($3) c (name), unnest($4) w (word)
                     WHERE strpos('' '' || schemas.plain_words(r.data ->> name) || '' '',
                                  '' '' || word || '' '') > 0)', its.table_name)
            USING its.rule, its.looks, its.columns, changed;
    END LOOP;
    RETURN NULL;
END
$$;
CREATE TRIGGER words_changed AFTER INSERT OR DELETE OR UPDATE OF labels, archived_at, list
    ON schemas.list_values FOR EACH ROW EXECUTE FUNCTION schemas.words_changed();

-- The records that are like this one for a rule, the nearest first.
CREATE FUNCTION schemas.records_alike(looking uuid, this uuid)
RETURNS TABLE (record uuid, owner uuid, far bigint)
LANGUAGE plpgsql STABLE
AS $$
DECLARE
    first schemas.alike;
    ranks int;
BEGIN
    SELECT a.* INTO first FROM schemas.alike a
    WHERE a.rule = looking AND a.record = this AND a.rank = 1;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT count(*) INTO ranks FROM schemas.alike a WHERE a.rule = looking AND a.record = this;
    RETURN QUERY
    SELECT f.record, f.owner, sum(n.near)
    FROM (SELECT a.record, a.owner FROM schemas.alike a
          WHERE a.keys && schemas.keys_near(
                    schemas.salt_of(looking, 1, first.same), first.wholes, first.cut)
              AND a.rule = looking AND a.rank = 1 AND a.same = first.same
              AND a.owner <> first.owner) f
         JOIN schemas.alike o ON o.rule = looking AND o.record = f.record
         JOIN schemas.alike mine
             ON mine.rule = looking AND mine.record = this AND mine.rank = o.rank,
         LATERAL (SELECT schemas.how_near(mine.wholes, mine.cut, o.wholes, o.cut) AS near) n
    WHERE n.near IS NOT NULL
    GROUP BY f.record, f.owner HAVING count(*) = ranks
    ORDER BY sum(n.near), f.record;
END
$$;

-- Two texts that are near have one of these in common: themselves, or what is left without one
-- of their letters. Only for the trial of a rule: there are too many of them to keep.
CREATE FUNCTION schemas.without_a_letter(salt text, wholes text[], cut text[])
RETURNS TABLE (key bigint, is_cut boolean)
LANGUAGE sql IMMUTABLE PARALLEL SAFE
AS $$
    SELECT DISTINCT hashtextextended(salt || '|' || left_of, 0), is_cut
    FROM (SELECT way, false AS is_cut FROM unnest(wholes) way
          UNION ALL SELECT way, true FROM unnest(cut) way) w,
         LATERAL (
             SELECT way AS left_of
             UNION ALL
             SELECT left(way, place - 1) || substr(way, place + 1)
             FROM generate_series(1, length(way)) place
             WHERE length(way) > 2 AND substr(way, place, 1) !~ '[0-9]') l
$$;
