-- The main address of an account, ticked by hand: those already there are not.
ALTER TABLE accounts.addresses ADD COLUMN is_primary boolean NOT NULL DEFAULT false;
-- One at most for each account.
CREATE UNIQUE INDEX addresses_primary_idx ON accounts.addresses (account_id) WHERE is_primary;
