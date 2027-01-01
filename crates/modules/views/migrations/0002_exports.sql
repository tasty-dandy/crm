-- What was given in a file, that no right follows any more: who did it and when are told by
-- its event. Neither the file nor what was searched is kept.
CREATE TABLE views.exports (
    id       uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Name of the list, in the words of that day.
    labels   jsonb NOT NULL,
    lines    bigint NOT NULL,
    -- Names of the columns that tell who someone is, in the language of the company.
    personal text
);
SELECT kernel.track_table('views.exports');
