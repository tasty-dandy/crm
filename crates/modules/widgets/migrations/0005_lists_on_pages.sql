-- There is only one kind of page: a list of records is placed on it, like a widget.
-- See `pages::upgrade`, that does the same in the settings that were kept.
INSERT INTO widgets.layouts (id, screen, definition)
-- The same id wherever this runs: an environment and its copies stay the same.
SELECT p.id, 'm_' || p.module || ':page:' || p.key,
    CASE WHEN o.id IS NULL
        THEN jsonb_build_array(main.section || jsonb_build_object('content', jsonb_build_array(list.item)))
        -- Its place waits for an object that is put aside alone.
        ELSE jsonb_build_object(
            'sections', jsonb_build_array(main.section || '{"content": []}'),
            'aside', jsonb_build_array(jsonb_build_object(
                'item', list.item, 'spot', '{"section": "main"}'::jsonb)))
    END
FROM widgets.pages p
LEFT JOIN schemas.objects o
    ON o.archived_at IS NOT NULL AND p.object = 'm_' || o.module || ':' || o.key,
LATERAL (SELECT jsonb_build_object('type', 'list', 'key', 'list', 'object', p.object)) list (item),
(SELECT '{"key": "main", "width": "full", "arrangement": "top"}'::jsonb) main (section)
WHERE p.kind = 'list';
UPDATE widgets.pages SET kind = 'widgets', object = NULL WHERE kind = 'list';
ALTER TABLE widgets.pages
    DROP COLUMN object,
    DROP CONSTRAINT pages_kind_check,
    -- A title only groups others in the menu: nobody opens it.
    ADD CONSTRAINT pages_kind_check CHECK (kind IN ('widgets', 'title'));
