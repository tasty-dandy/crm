-- Who had the record enter the step where it is, for what this step does with the person,
-- at once or later. None if nobody did: time, another program.
ALTER TABLE workflows.instances ADD COLUMN person_id uuid;
-- The same for what could not be done, to try again, and for what had an automation start.
ALTER TABLE workflows.failures ADD COLUMN person_id uuid;
ALTER TABLE workflows.runs ADD COLUMN person_id uuid;
-- The field that a box left as it was: it goes to the person, and nobody was there.
ALTER TABLE workflows.passages ADD COLUMN kept jsonb;
