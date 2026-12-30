-- Each field tells how it is filled, and no longer only with what:
-- {"country": {"mode": "constant", "value": "FR"}}. See the type `Fill`.
UPDATE presets.presets SET
    fields = (
        SELECT COALESCE(jsonb_object_agg(
            key, jsonb_build_object('mode', 'constant', 'value', value)), '{}')
        FROM jsonb_each(fields)
    ),
    extended = (
        SELECT COALESCE(jsonb_object_agg(
            key, jsonb_build_object('mode', 'constant', 'value', value)), '{}')
        FROM jsonb_each(extended)
    );
