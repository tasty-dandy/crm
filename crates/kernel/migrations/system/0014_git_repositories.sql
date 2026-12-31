-- Where each tenant keeps the versions of its settings.
CREATE TABLE system.git_repositories (
    id         uuid PRIMARY KEY,
    tenant_id  uuid NOT NULL UNIQUE DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    url        text NOT NULL,
    username   text,
    -- Last time it was asked whether the CRM can write there.
    checked_at timestamptz NOT NULL DEFAULT now(),
    -- What was wrong then: a reason of the kernel. NULL if nothing was.
    problem    text,
    UNIQUE (tenant_id, id)
);
-- Two tenants would write over each other.
CREATE UNIQUE INDEX git_repositories_url_key
    ON system.git_repositories (lower(regexp_replace(url, '\.git$', '')));
SELECT system.protect_table('system.git_repositories');
SELECT system.track_table('system.git_repositories');

-- Encrypted, and apart so that former keys are not kept in the history.
CREATE TABLE system.git_repository_keys (
    repository_id uuid PRIMARY KEY,
    tenant_id     uuid NOT NULL DEFAULT system.current_tenant() REFERENCES system.tenants (id),
    access_key    bytea NOT NULL,
    FOREIGN KEY (tenant_id, repository_id) REFERENCES system.git_repositories (tenant_id, id)
);
SELECT system.protect_table('system.git_repository_keys');
