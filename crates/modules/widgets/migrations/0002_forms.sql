-- The forms that a tenant writes in its modules: what draws a widget, in
-- TypeScript, and the places where information goes. The program never runs this
-- code: it only gives it to a browser, in a frame of its own.
CREATE TABLE widgets.forms (
    id          uuid PRIMARY KEY,
    -- Key of the module that it belongs to. Never changes.
    module      text NOT NULL,
    -- Made from its name in English. Never changes.
    key         text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- One version per language: {"fr": "Entonnoir"}.
    labels      jsonb NOT NULL,
    -- See the type FormPlace of the program.
    places      jsonb NOT NULL,
    -- Keys of what it may do besides showing what it is given.
    rights      text[] NOT NULL,
    -- Content of each file, by name. The one named after the form comes first.
    files       jsonb NOT NULL,
    -- SHA-256 of all of them.
    fingerprint text NOT NULL,
    UNIQUE (module, key)
);
SELECT kernel.track_table('widgets.forms');
SELECT kernel.guard_settings('widgets.forms');
