-- The automations that a tenant makes in its modules, beside its workflows. Settings only.
CREATE TABLE workflows.automations (
    id         uuid PRIMARY KEY,
    -- Key of the module. The program checks it: another block has them.
    module     text NOT NULL,
    -- Never changes.
    key        text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- One version per language: {"fr": "Accueillir un nouveau client"}.
    labels     jsonb NOT NULL,
    -- Type of the records that it is about. Never changes.
    object     text NOT NULL,
    -- One more each time that what it does changes.
    version    int NOT NULL CHECK (version > 0),
    -- What starts it, and its boxes. See the type Automation of the program.
    definition jsonb NOT NULL,
    -- Where the boxes are drawn, by key: {"ticket": {"x": 0, "y": 160}}. Apart from what it
    -- does: moving one makes no new version.
    places     jsonb NOT NULL DEFAULT '{}',
    UNIQUE (module, key)
);
SELECT kernel.track_table('workflows.automations');
SELECT kernel.guard_settings('workflows.automations');
