-- Where the steps are drawn, by key: {"running": {"x": 400, "y": 0}}. Apart from what the
-- workflow does: moving one makes no new version.
ALTER TABLE workflows.workflows ADD COLUMN places jsonb NOT NULL DEFAULT '{}';
