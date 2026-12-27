ALTER TABLE accounts.accounts
    ADD COLUMN assigned_user_id uuid,
    ADD FOREIGN KEY (tenant_id, assigned_user_id)
        REFERENCES kernel.memberships (tenant_id, user_id);
CREATE INDEX accounts_assigned_user_idx ON accounts.accounts (tenant_id, assigned_user_id);
