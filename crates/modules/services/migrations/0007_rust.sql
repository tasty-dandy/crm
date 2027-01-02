-- The services written in Rust that a module has: a file of a registry, a version of it, and
-- what this file tells of itself. Nobody types anything of it.
CREATE TABLE services.rust_services (
    id         uuid PRIMARY KEY,
    -- Key of the module that it belongs to. Never changes.
    module     text NOT NULL,
    -- From the file that it was added with. Never changes.
    key        text NOT NULL CHECK (key ~ '^[a-z][a-z0-9_]*$'),
    -- One version per language: {"fr": "Calculer un prix"}. From the file.
    labels     jsonb NOT NULL,
    -- See the type RustDefinition of the program. The file itself is in the system database,
    -- by its digest: see system.service_files.
    definition jsonb NOT NULL,
    UNIQUE (module, key)
);
SELECT kernel.track_table('services.rust_services');
SELECT kernel.guard_settings('services.rust_services');
