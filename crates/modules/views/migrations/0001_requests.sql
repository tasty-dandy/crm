-- What programs asked to be done, by the number that they gave to it: the same one asked
-- again is not done twice. Each environment has its own, and forgets them after a while.
CREATE TABLE views.requests (
    id        uuid PRIMARY KEY,
    -- Nobody for a token of the company.
    user_id   uuid,
    -- What was asked with this number, as a hash: the values can be about people.
    asked     text NOT NULL,
    -- The record that it led to. Empty while it is being done.
    object    text,
    object_id uuid,
    at        timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX requests_at_idx ON views.requests (at);
