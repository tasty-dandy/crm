-- The events that the tenant makes: « Installation demandée ». A module brings each
-- one, for all the modules that need it. Settings only: what is sent is in the journal.
CREATE TABLE schemas.events (
    id     uuid PRIMARY KEY,
    -- Key of the module that brings it. Never changes.
    module text NOT NULL,
    -- Made from its name in English. Never changes, and no other event has it,
    -- whatever its module.
    key    text NOT NULL UNIQUE CHECK (key ~ '^[a-z][a-z0-9_]{0,39}$'),
    -- One version per language: {"fr": "Installation demandée"}.
    labels jsonb NOT NULL
);
SELECT kernel.track_table('schemas.events');
SELECT kernel.guard_settings('schemas.events');
-- Its fields are those of a schema like the others, whose target is
-- « m_installation.event:installation_requested ». No table has their values.
