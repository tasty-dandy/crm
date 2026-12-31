-- A page has widgets, or it is the list of a type of record. A title only groups
-- others in the menu: nobody opens it.
ALTER TABLE widgets.pages
    ADD COLUMN kind text NOT NULL DEFAULT 'widgets' CHECK (kind IN ('widgets', 'list', 'title')),
    -- Type of the records of a list, in the module of the page.
    ADD COLUMN object text,
    -- What it is under in the menu, one level below: a type of record, the screen of
    -- another page, or a title. NULL: nothing.
    ADD COLUMN under text,
    ADD CHECK ((kind = 'list') = (object IS NOT NULL)),
    ADD CHECK (kind <> 'title' OR under IS NULL);
