-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('accounts.address_types');
SELECT kernel.guard_settings('accounts.industries');
