-- Which records a role lets see, by permission: {"accounts.read": "team"}. All
-- of them for those that are missing.
ALTER TABLE kernel.roles ADD COLUMN scopes jsonb NOT NULL DEFAULT '{}'
    CHECK (jsonb_typeof(scopes) = 'object');
