-- Servers other than that of this database: how to connect, and their room.

ALTER TABLE system.servers
    ADD COLUMN username text,
    -- Encrypted with the key of the CRM, and bound to the id of the server.
    ADD COLUMN password bytea,
    -- What the CRM may use of its disk, in billions of bytes, as told by the
    -- administrator: PostgreSQL does not tell the size of the disk.
    ADD COLUMN space_gb int CHECK (space_gb > 0),
    -- Since when it was found not to answer. NULL if it did the last time.
    ADD COLUMN unreachable_since timestamptz,
    ADD CONSTRAINT servers_login_check
        CHECK ((host IS NULL) = (username IS NULL) AND (host IS NULL) = (password IS NULL)),
    ADD CONSTRAINT servers_address_key UNIQUE (host, port);
