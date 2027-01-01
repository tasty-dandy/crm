-- How the values of a field are typed and shown, among the formats of its type.
-- NULL for a type without any.
ALTER TABLE schemas.fields ADD COLUMN format text;
UPDATE schemas.fields SET format = 'single_line' WHERE type = 'text';
ALTER TABLE schemas.fields
    ADD CONSTRAINT fields_format_check CHECK (CASE type
        WHEN 'text' THEN format IS NOT NULL
            AND format IN ('single_line', 'multiline', 'mermaid')
        ELSE format IS NULL
    END),
    -- A diagram is not written like a number of contract.
    ADD CONSTRAINT fields_diagram_check
        CHECK (format IS DISTINCT FROM 'mermaid' OR norm IS NULL);
