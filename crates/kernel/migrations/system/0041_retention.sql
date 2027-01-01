-- How long a company keeps the people whom nobody hears of any more.
ALTER TABLE system.tenants
    ADD retention_years int NOT NULL DEFAULT 3 CHECK (retention_years BETWEEN 1 AND 10);
