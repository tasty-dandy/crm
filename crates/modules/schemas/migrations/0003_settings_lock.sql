-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('schemas.schemas');
SELECT kernel.guard_settings('schemas.fields');
