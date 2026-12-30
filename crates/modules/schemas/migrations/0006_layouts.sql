-- Where the tables of a diagram were moved to, the same for everyone.
CREATE TABLE schemas.layouts (
    id     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Name of the object that the diagram is about, e.g. "account".
    object text NOT NULL UNIQUE,
    -- By key of a table: {"accounts.accounts": {"x": 40, "y": -120}}. The others have the
    -- place that the diagram gives them.
    places jsonb NOT NULL CHECK (jsonb_typeof(places) = 'object')
);
SELECT kernel.track_table('schemas.layouts');
SELECT kernel.guard_settings('schemas.layouts');
