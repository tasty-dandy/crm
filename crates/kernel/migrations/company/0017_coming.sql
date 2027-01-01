-- The agenda can be read: what comes next, of one type of record or of one event, page
-- after page. Each row says the type of its record. The modules tell it of what they
-- planned before: only they know it.
ALTER TABLE kernel.reminders ADD object_type text;
UPDATE kernel.reminders SET object_type = split_part(kind, '.', 1) WHERE rule_id IS NULL;
CREATE INDEX reminders_object_idx ON kernel.reminders (object_type, due_at, id);
CREATE INDEX reminders_kind_idx ON kernel.reminders (kind, due_at, id);
