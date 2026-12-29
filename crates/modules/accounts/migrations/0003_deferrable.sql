-- A version of the settings removes and adds rows before all of them agree.
ALTER TABLE accounts.industries
    ALTER CONSTRAINT industries_parent_id_fkey DEFERRABLE;
ALTER TABLE accounts.accounts
    ALTER CONSTRAINT accounts_industry_id_fkey DEFERRABLE;
ALTER TABLE accounts.addresses
    ALTER CONSTRAINT addresses_kind_fkey DEFERRABLE;
