-- A field can have files: a photo, a contract. Its value is the id of a file, or several ids:
-- see `kernel.files`. No key leads there: the company may have got the value without the file.
ALTER TABLE schemas.fields
    DROP CONSTRAINT fields_type_check,
    ADD CONSTRAINT fields_type_check CHECK (type IN
        ('text', 'number', 'boolean', 'date', 'list', 'link', 'file', 'object')),
    -- What it accepts.
    ADD COLUMN accepts text CHECK (accepts IN ('images', 'documents', 'any')),
    -- The largest file, in megabytes.
    ADD COLUMN max_size int CHECK (max_size BETWEEN 1 AND 100),
    ADD CONSTRAINT fields_file_check CHECK ((type = 'file') = (accepts IS NOT NULL)
        AND (type = 'file') = (max_size IS NOT NULL));
