-- Name of the program that added it, or that changed where it leads: a person approves its
-- sites in each environment before anything is called there (`system.approved_sites`). Empty
-- for one that only people wrote.
ALTER TABLE services.contracts ADD COLUMN program text;
