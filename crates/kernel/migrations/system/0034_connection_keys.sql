-- What opens a tenant for a program that works for a person. Only the hash is kept: the key
-- itself is shown once. What it may do is in the database of the tenant, in
-- kernel.connections, under the same id.
--
-- Not tracked: a hash has nothing to do in a history, and the connection has its own.
CREATE TABLE system.connection_keys (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- Whoever loses their access loses these for good, at the same time.
    user_id    uuid NOT NULL REFERENCES system.users (id),
    key_hash   text NOT NULL UNIQUE
);
CREATE INDEX connection_keys_user_idx ON system.connection_keys (tenant_id, user_id);
SELECT system.protect_table('system.connection_keys');
CREATE POLICY presented_key ON system.connection_keys
    FOR SELECT USING (key_hash = system.presented_secret());

-- The connection through which a person did something. Not when the system reacts to it.
CREATE FUNCTION system.current_connection() RETURNS uuid
LANGUAGE sql STABLE
AS $$
    SELECT CASE WHEN system.current_actor() LIKE 'user:%'
                THEN NULLIF(current_setting('app.connection_id', true), '')::uuid END
$$;
ALTER TABLE system.events ADD connection_id uuid DEFAULT system.current_connection();
