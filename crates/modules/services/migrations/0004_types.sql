-- A service now has a type, and calls a method of a contract. Those that were described by
-- hand go, with what they filled: there were only trials of them.
DELETE FROM services.fills f USING services.services s
WHERE f.service = 'm_' || s.module || ':' || s.key AND s.definition->>'contract' IS NULL;
DELETE FROM services.services WHERE definition->>'contract' IS NULL;
