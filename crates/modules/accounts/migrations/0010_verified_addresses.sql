-- Whether an address is as a service found it, and where it is then. Those already there were
-- never checked.
ALTER TABLE accounts.addresses
    ADD COLUMN is_verified boolean NOT NULL DEFAULT false,
    ADD COLUMN latitude double precision CHECK (latitude BETWEEN -90 AND 90),
    ADD COLUMN longitude double precision CHECK (longitude BETWEEN -180 AND 180),
    -- Both, or none.
    ADD CHECK ((latitude IS NULL) = (longitude IS NULL));
