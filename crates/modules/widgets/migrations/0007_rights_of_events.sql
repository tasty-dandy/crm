-- Who can press a button is now told by the event that it sends, for all those that send it:
-- each role that one of them named is given to the event. See `store::upgrade`, that does the
-- same in the settings that were kept.
UPDATE schemas.events e SET roles = now.roles
FROM (
    SELECT substring(w.definition #>> '{button,event}' FROM '[^:]*$') AS key,
           array_agg(DISTINCT role.id::uuid) AS roles
    FROM widgets.widgets w,
        jsonb_array_elements_text(w.definition #> '{button,roles}') AS role (id)
    WHERE jsonb_typeof(w.definition #> '{button,roles}') = 'array'
    GROUP BY 1
) now
WHERE e.key = now.key;

UPDATE widgets.widgets SET definition = definition #- '{button,roles}'
WHERE definition #> '{button,roles}' IS NOT NULL;
