-- The versions of the settings of each tenant, in a single line. One never
-- changes: what is applied comes from here, never from the git repository.
CREATE TABLE system.settings_versions (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    number     int NOT NULL CHECK (number > 0),
    -- What the administrator says it changes. NULL for the first one.
    name       text,
    -- Id of the commit: it depends on all the content, and on what came before.
    commit_id  text NOT NULL,
    created_by text NOT NULL DEFAULT system.current_actor(),
    created_at timestamptz NOT NULL,
    UNIQUE (tenant_id, id),
    UNIQUE (tenant_id, number)
);
SELECT system.protect_table('system.settings_versions');
SELECT system.track_table('system.settings_versions');

-- Apart: too big for the history, that would only repeat it.
CREATE TABLE system.settings_version_files (
    version_id uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    -- Content by path: the settings, and the form of the tables they need.
    files      jsonb NOT NULL,
    -- What leads there from the version before, or from nothing.
    migration_path text NOT NULL,
    migration  text NOT NULL,
    -- When it reached the git repository.
    sent_at    timestamptz,
    FOREIGN KEY (tenant_id, version_id) REFERENCES system.settings_versions (tenant_id, id)
);
SELECT system.protect_table('system.settings_version_files');

-- The one that a tenant has.
ALTER TABLE system.tenants ADD version_id uuid REFERENCES system.settings_versions (id);
