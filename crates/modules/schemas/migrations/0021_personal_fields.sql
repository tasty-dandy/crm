-- Any field can tell who someone is, whatever it belongs to: it does not until someone says
-- so. What was inside a group had no answer. No trigger sees it: nobody changed anything.
ALTER TABLE schemas.fields
    ALTER COLUMN personal TYPE boolean USING COALESCE(personal, false),
    ALTER COLUMN personal SET DEFAULT false,
    ALTER COLUMN personal SET NOT NULL;

-- The fields supplied by the CRM that the tenant says to be personal, besides those that the
-- code already tells. One that the code tells later stays here too: if it does not any more
-- one day, it is still what the tenant said.
CREATE TABLE schemas.personal_fields (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Full name of the table: « accounts.accounts ».
    table_name text NOT NULL,
    key        text NOT NULL,
    UNIQUE (table_name, key)
);
SELECT kernel.track_table('schemas.personal_fields');
SELECT kernel.guard_settings('schemas.personal_fields');
