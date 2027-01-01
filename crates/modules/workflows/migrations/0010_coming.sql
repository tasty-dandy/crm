-- The type of the records of the automations that already wait: see kernel.reminders.
UPDATE kernel.reminders m SET object_type = r.object
FROM workflows.passages p JOIN workflows.runs r ON r.id = p.run_id
WHERE p.id = m.rule_id;
