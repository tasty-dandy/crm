-- The branches of copies that were deleted, until they are out of the git
-- repository too.
CREATE TABLE system.git_branches_gone (
    production_id uuid NOT NULL REFERENCES system.tenants (id) ON DELETE CASCADE,
    name          text NOT NULL,
    PRIMARY KEY (production_id, name)
);
