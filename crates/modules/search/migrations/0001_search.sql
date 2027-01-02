-- The search of the whole CRM. All of this is made again from the records, but for the last
-- table: none of it is tracked, nor copied from an environment to another.

-- What a value is found by: small letters, no accents, and the other ways to write it.
CREATE FUNCTION search.plain(value text, kind text) RETURNS text
LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
AS $$
DECLARE
    plain  text := schemas.plain_label(value);
    digits text;
BEGIN
    IF kind = 'date' THEN
        RETURN concat_ws(' ', plain, to_char(value::date, 'DD/MM/YYYY'),
                         to_char(value::date, 'DDMMYYYY'));
    END IF;
    IF kind = 'number' THEN
        plain := trim_scale(value::numeric)::text;
        RETURN concat_ws(' ', value, plain, replace(plain, '.', ','));
    END IF;
    -- A phone, an IBAN, a number of company: people write them with or without spaces.
    IF length(plain) > 60 OR plain !~ '^[a-z0-9 ().+/_-]+$' THEN
        RETURN plain;
    END IF;
    digits := regexp_replace(plain, '[^0-9]', '', 'g');
    IF length(digits) < 6 THEN
        RETURN plain;
    END IF;
    IF plain ~ '[a-z]' THEN
        RETURN concat_ws(' ', plain, regexp_replace(plain, '[^a-z0-9]', '', 'g'));
    END IF;
    -- The code of a country has one to three digits, and a phone is dialled without it.
    RETURN concat_ws(' ', plain, digits, CASE WHEN plain LIKE '+%' THEN
        '0' || substr(digits, 2) || ' 0' || substr(digits, 3) || ' 0' || substr(digits, 4) END);
END
$$;

-- Every piece of two or three letters of the words of a text: what finds a part of a word.
-- PostgreSQL would compile it at each call, which takes a hundred times longer than the rest.
CREATE FUNCTION search.pieces(plain text) RETURNS text[]
LANGUAGE sql IMMUTABLE PARALLEL SAFE SET jit = off
AS $$
    SELECT COALESCE(array_agg(DISTINCT substr(w.word, i.start, n.size)), '{}')
    FROM regexp_split_to_table(plain, ' ') w (word)
        CROSS JOIN (VALUES (2), (3)) n (size)
        CROSS JOIN LATERAL generate_series(1, length(w.word) - n.size + 1) i (start)
$$;

-- Each record of a type that is searched, or that one of them leads to.
CREATE TABLE search.names (
    record_id uuid PRIMARY KEY,
    -- Its type, e.g. "account".
    object    text NOT NULL,
    name      text NOT NULL,
    plain     text NOT NULL,
    pieces    text[] NOT NULL,
    archived  boolean NOT NULL
);
CREATE INDEX names_object_idx ON search.names (object);
CREATE INDEX names_pieces_idx ON search.names USING gin (pieces);

-- Each value that can be found, of the records that are not archived.
CREATE TABLE search.entries (
    id        bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    object    text NOT NULL,
    record_id uuid NOT NULL,
    -- The field: "accounts.accounts/name", or the id of one that the company added.
    source    text NOT NULL,
    -- As it is told. A masked one only has its end.
    value     text,
    plain     text,
    pieces    text[],
    -- What a value leads to: a key of a list, a country, a person, a record. It is found by
    -- what this is called now. Of a masked one, what only its whole value gives.
    code      text
);
CREATE INDEX entries_record_idx ON search.entries (record_id);
CREATE INDEX entries_object_idx ON search.entries (object);
CREATE INDEX entries_pieces_idx ON search.entries USING gin (pieces);
CREATE INDEX entries_code_idx ON search.entries (code, source) WHERE code IS NOT NULL;

-- The types of record that are there, and how far it went since what is searched changed.
CREATE TABLE search.indexed (
    object    text PRIMARY KEY,
    -- Of all that says what is searched, and how.
    signature text NOT NULL,
    -- The last record done. All of them are once `done`.
    cursor    uuid,
    done      boolean NOT NULL DEFAULT false
);

-- When this was last looked at. At most one row.
CREATE TABLE search.state (
    only_one boolean PRIMARY KEY DEFAULT true CHECK (only_one),
    -- False once a setting changes.
    checked  boolean NOT NULL,
    -- The last version of the settings that was applied.
    applied  bigint NOT NULL
);

-- The last records that each person opened. It is for them alone.
CREATE TABLE search.opened (
    user_id   uuid NOT NULL,
    object    text NOT NULL,
    record_id uuid NOT NULL,
    opened_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, record_id)
);
CREATE INDEX opened_record_idx ON search.opened (record_id);
