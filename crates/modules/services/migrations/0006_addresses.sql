-- The addresses are found with the service of the CRM, until the company chooses another one
-- or none, which an empty service says. One that it chose already stays.
-- The same id everywhere: a tenant and its copies have the same settings.
INSERT INTO services.fills (id, target, service, fields)
VALUES (md5('services.fills:accounts.addresses')::uuid, 'accounts.addresses', 'crm:find_address',
    '[{"output": "line1", "field": "line1"},
      {"output": "postal_code", "field": "postal_code"},
      {"output": "city", "field": "city"},
      {"output": "is_verified", "field": "is_verified"},
      {"output": "latitude", "field": "latitude"},
      {"output": "longitude", "field": "longitude"}]')
ON CONFLICT (target) DO NOTHING;
