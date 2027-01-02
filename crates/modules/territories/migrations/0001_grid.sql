-- The sizes of cells that the company works with, by the levels of H3: a greater level has
-- smaller cells. No row until someone chooses: the first ones are in the program.
CREATE TABLE territories.grid (
    -- Always the same: a company has one grid, and its copies have the same one.
    id       uuid PRIMARY KEY DEFAULT '7e771702-1e50-4000-8000-000000000001'
             CHECK (id = '7e771702-1e50-4000-8000-000000000001'),
    -- Level of the largest cells, then of the smallest.
    largest  smallint NOT NULL CHECK (largest BETWEEN 3 AND 9),
    smallest smallint NOT NULL CHECK (smallest BETWEEN 3 AND 9),
    CHECK (largest <= smallest)
);
SELECT kernel.track_table('territories.grid');
SELECT kernel.guard_settings('territories.grid');

-- The smallest cell of each address that has a position. Worked out by the program, that can
-- make it again.
CREATE TABLE territories.positions (
    -- Full name of the table of the address, then its row.
    table_name text NOT NULL,
    row_id     uuid NOT NULL,
    cell       bigint NOT NULL,
    PRIMARY KEY (table_name, row_id)
);
CREATE INDEX positions_cell_idx ON territories.positions (cell);

-- How far each table went since the smallest level changed.
CREATE TABLE territories.computed (
    table_name text PRIMARY KEY,
    level      smallint NOT NULL,
    -- The last row done. All of them are once `done`.
    cursor     uuid,
    done       boolean NOT NULL DEFAULT false
);

CREATE FUNCTION territories.level(cell bigint) RETURNS int
LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT
RETURN ((cell >> 52) & 15)::int;

-- The cell of this level that holds this one, smaller or the same. By its code, never by where
-- it is: cells do not fit exactly in each other, and a place would be in two of them.
CREATE FUNCTION territories.parent(cell bigint, level int) RETURNS bigint
LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT
RETURN (cell & ~(15::bigint << 52)) | (level::bigint << 52) | ((1::bigint << (3 * (15 - level))) - 1);
