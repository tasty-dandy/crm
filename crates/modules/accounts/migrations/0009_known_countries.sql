-- Any two letters were accepted. NOT VALID leaves older addresses alone: their
-- country is corrected the next time someone edits them.
ALTER TABLE accounts.addresses
    ADD CONSTRAINT addresses_country_fkey
    FOREIGN KEY (country) REFERENCES kernel.countries NOT VALID;
