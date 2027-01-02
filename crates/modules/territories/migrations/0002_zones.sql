-- Sets of zones that the company brings with a file of contours: postal codes, districts, or
-- its own. A zone is some cells, with properties.
CREATE TABLE territories.zone_sets (
    id          uuid PRIMARY KEY,
    -- Lists, guards and reports name its properties with it. Never changes.
    key         text NOT NULL UNIQUE,
    name        text NOT NULL UNIQUE,
    -- Where the file comes from, and what its licence wants to be shown.
    source      text,
    notice      text,
    -- [{"source": "code_postal", "key": "code_postal", "name": "Code postal", "kind": "text",
    --   "role": "identifier"}]: `source` is its name in the file.
    columns     jsonb NOT NULL CHECK (jsonb_typeof(columns) = 'array'),
    -- What the history of the set tells of its zones.
    zones       int NOT NULL,
    file_name   text NOT NULL,
    version     int NOT NULL DEFAULT 1
);
SELECT kernel.track_table('territories.zone_sets');

-- A file, and what was chosen about it. It is kept: a change of levels works out the cells
-- again from it.
CREATE TABLE territories.zone_files (
    id          uuid PRIMARY KEY,
    set_id      uuid REFERENCES territories.zone_sets (id) ON DELETE SET NULL,
    -- `draft` until it is saved, `current` for its set, then `gone` until it is swept.
    state       text NOT NULL CHECK (state IN ('draft', 'current', 'gone')),
    file_name   text NOT NULL,
    -- Properties found in it: [{"source", "kind", "samples", "filled", "distinct"}].
    found       jsonb NOT NULL,
    -- How many contours it has.
    features    int NOT NULL,
    name        text NOT NULL,
    source      text,
    notice      text,
    columns     jsonb NOT NULL,
    -- The smallest of two zones wins, where nobody chose.
    smallest_wins boolean NOT NULL DEFAULT false,
    -- [[3, 7]]: the contour 3 wins over the contour 7.
    winners     jsonb NOT NULL DEFAULT '[]',
    sent_at     timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX zone_files_current_idx ON territories.zone_files (set_id) WHERE state = 'current';

CREATE TABLE territories.contours (
    file_id     uuid NOT NULL REFERENCES territories.zone_files (id) ON DELETE CASCADE,
    number      int NOT NULL,
    properties  jsonb NOT NULL,
    -- As `contours.rs` writes them. Empty when it has no surface.
    contour     bytea NOT NULL,
    -- With fewer points, to be seen from far.
    outline     bytea NOT NULL,
    mark        text NOT NULL,
    west        double precision,
    south       double precision,
    east        double precision,
    north       double precision,
    -- In square kilometres.
    area        double precision NOT NULL,
    PRIMARY KEY (file_id, number)
);

CREATE TABLE territories.zones (
    id          uuid PRIMARY KEY,
    set_id      uuid NOT NULL REFERENCES territories.zone_sets (id) ON DELETE CASCADE,
    -- The same from a file to the next one.
    code        text NOT NULL,
    title       text NOT NULL,
    -- By key of a column of the set.
    properties  jsonb NOT NULL,
    -- Of its contour, in the current file.
    number      int NOT NULL,
    UNIQUE (set_id, code)
);
CREATE INDEX zones_number_idx ON territories.zones (set_id, number);

-- The cells of a file for some levels. The ones before are used until those are done.
CREATE TABLE territories.computations (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    file_id     uuid NOT NULL REFERENCES territories.zone_files (id) ON DELETE CASCADE,
    largest     smallint NOT NULL,
    smallest    smallint NOT NULL,
    -- The last contour done.
    cursor      int NOT NULL DEFAULT 0,
    done        boolean NOT NULL DEFAULT false,
    -- The zones of the set are where it says.
    active      boolean NOT NULL DEFAULT false,
    UNIQUE (file_id, largest, smallest)
);

-- Put together when they fill the one above.
CREATE TABLE territories.zone_cells (
    computation bigint NOT NULL REFERENCES territories.computations (id) ON DELETE CASCADE,
    cell        bigint NOT NULL,
    number      int NOT NULL,
    PRIMARY KEY (computation, cell, number)
);
CREATE INDEX zone_cells_number_idx ON territories.zone_cells (computation, number);

-- How many of the smallest cells each contour has.
CREATE TABLE territories.zone_sizes (
    computation bigint NOT NULL REFERENCES territories.computations (id) ON DELETE CASCADE,
    number      int NOT NULL,
    cells       bigint NOT NULL,
    PRIMARY KEY (computation, number)
);

-- Contours that have the same cells. `first` is always the lowest number.
CREATE TABLE territories.overlaps (
    computation bigint NOT NULL REFERENCES territories.computations (id) ON DELETE CASCADE,
    first       int NOT NULL,
    second      int NOT NULL,
    cells       bigint NOT NULL,
    PRIMARY KEY (computation, first, second)
);

-- A cell, then all those that hold it, up to this level.
CREATE FUNCTION territories.holders(cell bigint, largest int) RETURNS bigint[]
LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT
RETURN ARRAY(SELECT territories.parent(cell, one)
             FROM generate_series(territories.level(cell), largest, -1) one);

-- The zone of a set where a cell is. The smallest cell that says it wins.
CREATE FUNCTION territories.zone_at(wanted uuid, cell bigint) RETURNS uuid
LANGUAGE sql STABLE PARALLEL SAFE STRICT
AS $$
    SELECT z.id
    FROM territories.zone_files f
         JOIN territories.computations c ON c.file_id = f.id AND c.active
         CROSS JOIN LATERAL (
             SELECT held.number FROM territories.zone_cells held
             WHERE held.computation = c.id
               AND held.cell = ANY (territories.holders(zone_at.cell, c.largest))
             ORDER BY territories.level(held.cell) DESC LIMIT 1) found
         JOIN territories.zones z ON z.set_id = f.set_id AND z.number = found.number
    WHERE f.set_id = wanted AND f.state = 'current'
$$;
