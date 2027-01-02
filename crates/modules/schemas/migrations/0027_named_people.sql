-- A link can name members of the company, or its teams, and then several.
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_link_check,
    ADD CONSTRAINT fields_link_check
        CHECK (type <> 'link' OR NOT multiple OR target IN ('user', 'team')),
    -- The only team whose people are offered. Whoever leaves it stays where they are.
    ADD COLUMN among_team uuid,
    -- The people named see the record, whatever their role limits them to.
    ADD COLUMN opens_record boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT fields_among_team_check CHECK (among_team IS NULL OR target = 'user'),
    ADD CONSTRAINT fields_opens_record_check
        CHECK (NOT opens_record OR target IN ('user', 'team'));

-- Whether a field opens its records to the people that it names.
CREATE FUNCTION schemas.opens_record(field uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT FROM schemas.fields f JOIN schemas.schemas s ON s.id = f.schema_id
        WHERE f.id = field AND f.opens_record AND f.archived_at IS NULL
            AND NOT schemas.is_archived(s.target)
    )
$$;
