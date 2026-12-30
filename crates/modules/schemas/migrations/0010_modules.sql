-- The modules that the tenant makes. All that is in them is settings: the
-- program never runs anything from here.
CREATE TABLE schemas.modules (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Never changes. The program checks that it is not one of its own.
    key          text NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9_]{0,49}$'),
    -- One version per language: {"fr": "Opportunités"}.
    labels       jsonb NOT NULL,
    -- The same, and maybe none.
    descriptions jsonb NOT NULL DEFAULT '{}',
    -- Keys of the modules whose objects it can use: those of the tenant, and
    -- "base" for that of the program. Someone chose them, they are never guessed.
    needs        text[] NOT NULL DEFAULT '{}'
);
SELECT kernel.track_table('schemas.modules');
-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('schemas.modules');
