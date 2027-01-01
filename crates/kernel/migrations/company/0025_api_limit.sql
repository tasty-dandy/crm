-- How many calls each connection may make in a minute. Without a row, the one of the program.
--
-- Not with the settings: it has to go down at once when a program gets carried away, even
-- where they are locked. It is not copied either.
CREATE TABLE kernel.api_limit (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    only_row         boolean NOT NULL DEFAULT true UNIQUE CHECK (only_row),
    calls_per_minute integer NOT NULL CHECK (calls_per_minute > 0)
);
SELECT kernel.track_table('kernel.api_limit');

-- The calls refused to each, on the last day when there were some. Only counted: a program
-- that gets carried away must not fill the history.
CREATE TABLE kernel.connection_refusals (
    connection_id uuid PRIMARY KEY REFERENCES kernel.connections (id),
    -- Where the tenant is.
    day           date NOT NULL,
    count         bigint NOT NULL,
    last_at       timestamptz NOT NULL,
    -- Its calls are refused until then.
    until         timestamptz NOT NULL
);
