-- Refused while the settings of the tenant are being changed.
SELECT kernel.guard_records('accounts.accounts');
SELECT kernel.guard_records('accounts.addresses');
