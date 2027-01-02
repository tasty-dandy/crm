-- Who received a record in turn in each team, and in which order: see `turns.rs`. Nothing leads
-- to the team nor to the person, which the kernel has. Neither tracked nor locked: the
-- history of each record says who it went to. A copy starts without any.
CREATE TABLE workflows.turns (
    team_id     uuid NOT NULL,
    person_id   uuid NOT NULL,
    -- The highest is that of whoever received the last one.
    rank        bigint NOT NULL,
    received_at timestamptz NOT NULL,
    PRIMARY KEY (team_id, person_id)
);

-- How someone of a team was chosen by a box.
ALTER TABLE workflows.passages ADD COLUMN chosen jsonb;
