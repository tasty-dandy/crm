-- The industry is held by its key, like every other value of a list.
ALTER TABLE accounts.accounts ADD COLUMN industry text;
UPDATE accounts.accounts a SET industry = v.key
FROM schemas.list_values v WHERE v.id = a.industry_id;
-- Its former index and foreign key go with it.
ALTER TABLE accounts.accounts DROP COLUMN industry_id;
ALTER TABLE accounts.accounts ADD CONSTRAINT accounts_industry_fkey
    FOREIGN KEY (industry_list, industry) REFERENCES schemas.list_values (list, key) DEFERRABLE;
CREATE INDEX accounts_industry_idx ON accounts.accounts (industry);
