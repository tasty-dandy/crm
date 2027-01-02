-- Who went from the CRM to the tool for reports, without signing in again. A visit ends with
-- the session of the CRM that it comes from: the tool asks about it again and again.
CREATE TABLE system.report_visits (
    id         uuid PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES system.sessions (id) ON DELETE CASCADE,
    -- The only one that is seen during this visit.
    tenant_id  uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    -- Hash of the code that the browser brings. Good once, for a minute.
    code_hash  text UNIQUE,
    expires_at timestamptz NOT NULL
);
CREATE INDEX report_visits_session_idx ON system.report_visits (session_id);
CREATE INDEX report_visits_tenant_idx ON system.report_visits (tenant_id);
