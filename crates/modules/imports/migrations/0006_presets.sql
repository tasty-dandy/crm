-- The preset that completes the records that an import makes. It is a setting, which a release
-- writes again and someone can delete: an import then says that it is gone, and waits.
ALTER TABLE imports.imports ADD COLUMN preset uuid;
