-- Country of reference that a tenant had before another was chosen. The currency that it
-- starts with is that of this country: changing the country never changes the currencies.
-- NULL as long as it did not change.
ALTER TABLE system.tenants ADD first_country text REFERENCES system.countries;
