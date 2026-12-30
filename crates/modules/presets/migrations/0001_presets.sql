-- Values to start with when something is created. Settings only: they never name
-- a person nor a record, and are the same in all the environments.
CREATE TABLE presets.presets (
    id       uuid PRIMARY KEY,
    -- What it fills, by its name in the schemas: "accounts.addresses". Never
    -- changes.
    target   text NOT NULL,
    -- One version per language: {"fr": "France"}.
    labels   jsonb NOT NULL,
    -- Values of the columns, by key: {"country": "FR"}.
    fields   jsonb NOT NULL,
    -- The same for the properties of the tenant.
    extended jsonb NOT NULL,
    UNIQUE (id, target)
);
SELECT kernel.track_table('presets.presets');
SELECT kernel.guard_settings('presets.presets');

-- The presets that the people with a profile can choose.
CREATE TABLE presets.profile_presets (
    id         uuid PRIMARY KEY,
    profile_id uuid NOT NULL
        REFERENCES kernel.profiles (id) ON DELETE CASCADE DEFERRABLE,
    preset_id  uuid NOT NULL,
    -- That of the preset.
    target     text NOT NULL,
    -- Applied without being asked for.
    is_default boolean NOT NULL,
    FOREIGN KEY (preset_id, target)
        REFERENCES presets.presets (id, target) ON DELETE CASCADE DEFERRABLE,
    CONSTRAINT profile_presets_key UNIQUE (profile_id, preset_id) DEFERRABLE,
    -- Another one can take its place in the same change.
    CONSTRAINT profile_presets_default_key
        EXCLUDE USING btree (profile_id WITH =, target WITH =) WHERE (is_default) DEFERRABLE
);
CREATE INDEX profile_presets_preset_idx ON presets.profile_presets (preset_id);
SELECT kernel.track_table('presets.profile_presets', 'preset_id');
SELECT kernel.guard_settings('presets.profile_presets');
