-- A yes or no of a linked table that a single row of each record can have at yes: see `one`.
ALTER TABLE schemas.fields
    ADD COLUMN only_one boolean NOT NULL DEFAULT false,
    -- And one of them always has it.
    ADD COLUMN always_one boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT fields_only_one_check
        CHECK (NOT only_one OR (type = 'boolean' AND NOT multiple)),
    ADD CONSTRAINT fields_always_one_check CHECK (only_one OR NOT always_one);
