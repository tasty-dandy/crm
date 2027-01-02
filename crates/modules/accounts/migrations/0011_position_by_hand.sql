-- Someone can say where an address is. Written otherwise since, it may not be there any more.
ALTER TABLE accounts.addresses
    ADD COLUMN is_position_outdated boolean NOT NULL DEFAULT false,
    ADD CHECK (NOT is_position_outdated OR latitude IS NOT NULL);
