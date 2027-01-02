-- The Snowflake account that a company has its data sent to, each night. Only a production has
-- one. It is here, and not with the settings: neither the git repository, nor a copy, nor a
-- backup of the database of the company ever has it.
CREATE TABLE system.snowflake (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL UNIQUE DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- "myorg-myaccount"
    account    text NOT NULL,
    username   text NOT NULL,
    role       text NOT NULL,
    -- What does the work there, and is paid for.
    warehouse  text NOT NULL,
    database   text NOT NULL,
    schema     text NOT NULL,
    -- Each day at this hour, in this timezone.
    hour       smallint NOT NULL CHECK (hour BETWEEN 0 AND 23),
    timezone   text NOT NULL,
    -- What Snowflake knows this CRM by. It is no secret.
    public_key text NOT NULL,
    UNIQUE (tenant_id, id)
);
SELECT system.protect_table('system.snowflake');
SELECT system.track_table('system.snowflake');

-- Encrypted, and apart so that no key is kept in the history.
CREATE TABLE system.snowflake_keys (
    link_id     uuid PRIMARY KEY,
    tenant_id   uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    private_key bytea NOT NULL,
    FOREIGN KEY (tenant_id, link_id) REFERENCES system.snowflake (tenant_id, id) ON DELETE CASCADE
);
SELECT system.protect_table('system.snowflake_keys');

-- How it goes. Nobody decided it: it is not in the history.
CREATE TABLE system.snowflake_states (
    link_id   uuid PRIMARY KEY,
    tenant_id uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- A try went well with what is above. Nothing is sent before.
    ready_at  timestamptz,
    -- Someone wants the data sent without waiting for the night.
    asked_at  timestamptz,
    -- The last time that they were sent, whether it went well or not.
    tried_at  timestamptz,
    -- The last time that it went well, and what went then.
    sent_at   timestamptz,
    sent_tables int,
    sent_rows bigint,
    -- Why the last time did not go well. See the type SnowflakeFailure of the module "feed".
    failure   jsonb,
    -- The tables that may be there: those that are not sent any more are taken away.
    tables    text[] NOT NULL DEFAULT '{}',
    FOREIGN KEY (tenant_id, link_id) REFERENCES system.snowflake (tenant_id, id) ON DELETE CASCADE
);
SELECT system.protect_table('system.snowflake_states');

-- The program looks each minute for those whose hour has come, in every company.
CREATE POLICY looked_after ON system.snowflake
    FOR SELECT USING (current_setting('app.looks_after_snowflake', true) = 'on');
CREATE POLICY looked_after ON system.snowflake_states
    FOR SELECT USING (current_setting('app.looks_after_snowflake', true) = 'on');
