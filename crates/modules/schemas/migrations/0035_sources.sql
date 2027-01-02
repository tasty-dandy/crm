-- A record can come from several others, and tell their history with its own.
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_link_check,
    ADD COLUMN tells_history boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT fields_tells_history_check
        CHECK (NOT tells_history OR (type = 'link' AND target NOT IN ('user', 'team')));
