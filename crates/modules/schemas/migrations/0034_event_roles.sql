-- Who can send an event of the tenant: whatever lets people do it asks for it. Nobody in
-- particular: those who can change the record that it is sent from.
ALTER TABLE schemas.events ADD COLUMN roles uuid[] NOT NULL DEFAULT '{}';
