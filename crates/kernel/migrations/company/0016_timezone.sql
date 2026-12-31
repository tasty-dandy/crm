-- Where nothing else is chosen, the time is that of this place: its IANA name, never a
-- number of hours, which changes with the season. The program checks it.
ALTER TABLE kernel.settings ADD timezone text NOT NULL DEFAULT 'Europe/Paris';

-- An event that a setting of a module asks for, about a record: « 30 days before the end
-- of the contract ». One at most for each rule and record, that moves with the date.
ALTER TABLE kernel.reminders ADD rule_id uuid;
CREATE UNIQUE INDEX reminders_rule_idx ON kernel.reminders (rule_id, object_id)
    WHERE rule_id IS NOT NULL;
