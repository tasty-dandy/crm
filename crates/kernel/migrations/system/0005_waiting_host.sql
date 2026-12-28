-- Host chosen, but whose addresses do not lead to this CRM yet. Tenants stay
-- where they are meanwhile. It replaces the one in use as soon as they do.
ALTER TABLE system.site
    ADD waiting_host text,
    -- What was last found there.
    ADD obstacle text CHECK (obstacle IN
        ('checking', 'unreachable', 'elsewhere', 'insecure', 'no_public_address')),
    ADD CONSTRAINT site_waiting CHECK ((waiting_host IS NULL) = (obstacle IS NULL));
