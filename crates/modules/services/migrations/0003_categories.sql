-- What the contracts are for: « Service de SMS ». One list for the whole company, so that
-- its modules speak of the same thing.
CREATE TABLE services.categories (
    id     uuid PRIMARY KEY,
    -- Made from its name in English. Never changes: a module that comes from another
    -- company finds the same category with it.
    key    text NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    labels jsonb NOT NULL
);
SELECT kernel.track_table('services.categories');
SELECT kernel.guard_settings('services.categories');

-- Key of its category, if someone chose one.
ALTER TABLE services.contracts ADD COLUMN category text;
