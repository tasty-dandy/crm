-- What the programs that make reports may read. Nothing at first: a type of record is only
-- there once an administrator chose it.
CREATE TABLE feed.exposed_objects (
    id       uuid PRIMARY KEY,
    -- The type of record: "account", or "user" for the people of the company.
    object   text NOT NULL UNIQUE,
    -- The columns of its tables that were chosen, and those that were not:
    -- "contact.last_name". One in neither came later.
    included text[] NOT NULL,
    excluded text[] NOT NULL,
    -- The fields of the company that were there then. Another one could have the same name
    -- later, and say who someone is.
    fields   uuid[] NOT NULL
);
SELECT kernel.track_table('feed.exposed_objects');
SELECT kernel.guard_settings('feed.exposed_objects');

-- What a row has in another table, read with it. Refused when there is too much: the other
-- table is read by pages.
CREATE FUNCTION feed.at_most(most int, total bigint, rows json) RETURNS json
LANGUAGE plpgsql IMMUTABLE
AS $$
BEGIN
    IF total > most THEN
        RAISE EXCEPTION 'too many linked rows' USING ERRCODE = 'CRM22';
    END IF;
    RETURN rows;
END
$$;
