-- The key to the service that proposes names in other languages, for the whole CRM. No row
-- while there is none: names are then typed by hand.
CREATE TABLE system.translation (
    -- A single row.
    single     boolean PRIMARY KEY DEFAULT true CHECK (single),
    -- What the encrypted key is bound to.
    id         uuid NOT NULL,
    access_key bytea NOT NULL,
    key_at     timestamptz NOT NULL DEFAULT now()
);
