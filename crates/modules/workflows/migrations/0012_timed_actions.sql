-- The actions that a step does some time after a record entered it, each one in the agenda
-- like its expiration. Key of the action, in the version that the record follows. None for
-- the expiration.
ALTER TABLE workflows.timers ADD COLUMN action text;

-- One that is refused keeps neither the next ones nor the expiration from happening: each
-- has its own failure, with the key of the action. None for what has the record advance.
ALTER TABLE workflows.failures ADD COLUMN action text;

-- Its step is over while an outside service is being called: what comes of it is noted, and
-- the call is never made again.
ALTER TABLE workflows.waiting_calls ADD COLUMN last boolean NOT NULL DEFAULT false;
