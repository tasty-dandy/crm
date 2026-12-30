-- Country of reference of a tenant. NULL until an administrator chooses one: it
-- is then that of its culture of reference.
ALTER TABLE system.tenants
    ADD country text CONSTRAINT tenants_country_known REFERENCES system.countries;
