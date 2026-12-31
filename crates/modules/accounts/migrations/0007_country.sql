-- Tells how the number of the company and its VAT number are written. Of the
-- reference in the system database: the program checks it.
ALTER TABLE accounts.accounts ADD COLUMN country text;
