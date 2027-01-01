-- The last day when each connection read each view, where the tenant is. Nothing to do in the
-- history, as `kernel.connection_uses`.
CREATE TABLE kernel.connection_views (
    connection_id uuid NOT NULL REFERENCES kernel.connections (id),
    -- Its name for the programs. What it was may be gone.
    view          text NOT NULL,
    last_day      date NOT NULL,
    PRIMARY KEY (connection_id, view)
);
CREATE INDEX connection_views_view_idx ON kernel.connection_views (view, last_day);
