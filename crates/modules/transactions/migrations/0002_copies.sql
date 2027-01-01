-- The method of the version before that it was copied from, when a service got a new version
-- of its contract. What its scripts read may not be there any more.
ALTER TABLE transactions.transactions ADD copied_from text;
