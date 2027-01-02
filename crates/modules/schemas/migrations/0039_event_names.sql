-- The key of an event now says where it comes from: « cases.standby », or
-- « cases.support_case.standby » for one that is made for a workflow. Those made before keep
-- theirs: the journal and the settings name them by it.
ALTER TABLE schemas.events DROP CONSTRAINT events_key_check;
ALTER TABLE schemas.events ADD CONSTRAINT events_key_check
    CHECK (key ~ '^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*){0,2}$');
