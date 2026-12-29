-- To administer a customer account with others. Kept once used or cancelled:
-- they tell who let whom in.
CREATE TABLE system.customer_invitations (
    id          uuid PRIMARY KEY,
    customer_id uuid NOT NULL REFERENCES system.customers (id),
    email       text NOT NULL,
    token_hash  text NOT NULL UNIQUE,
    invited_by  uuid NOT NULL REFERENCES system.users (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    accepted_at timestamptz,
    revoked_at  timestamptz
);
CREATE INDEX customer_invitations_customer_idx ON system.customer_invitations (customer_id);
