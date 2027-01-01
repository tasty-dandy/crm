-- The type of the records of what was already planned: see kernel.reminders.
UPDATE kernel.reminders r SET object_type = a.object
FROM agenda.rules a WHERE a.id = r.rule_id;
