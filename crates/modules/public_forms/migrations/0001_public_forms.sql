-- The forms that a tenant gives to people who have no account: what they ask, and which
-- record their answers make or complete. Settings only.
CREATE TABLE public_forms.forms (
    id         uuid PRIMARY KEY,
    -- Key of its module, then its own. Neither ever changes. The program checks them, and
    -- the rest: other blocks have them.
    module     text NOT NULL,
    key        text NOT NULL UNIQUE,
    labels     jsonb NOT NULL,
    -- Type of the record, and key of the exact duplicate rule that finds it. NULL to make
    -- one each time.
    object     text NOT NULL,
    rule       text,
    -- Key of the event that it sends, made and kept with it.
    event      text NOT NULL UNIQUE,
    -- [{"field": "extended.email", "labels": {…}, "help": {…}, "required": true}]
    questions  jsonb NOT NULL CHECK (jsonb_typeof(questions) = 'array'),
    -- What each record is given without being asked: {"extended.origin": "site"}.
    presets    jsonb NOT NULL CHECK (jsonb_typeof(presets) = 'object'),
    -- Languages in which it can be read, besides that of the tenant.
    languages  jsonb NOT NULL CHECK (jsonb_typeof(languages) = 'array'),
    -- What is said once it is sent, or the page where the visitor goes.
    thanks     jsonb,
    page       text CHECK (page IS NULL OR thanks IS NULL),
    -- What is said while it is closed.
    closed     jsonb,
    -- {"text": {…}, "required": true}
    consent    jsonb,
    -- Whether what says where a visitor comes from (`utm_source`…) is kept.
    campaign   boolean NOT NULL,
    -- One more each time it is saved.
    version    int NOT NULL CHECK (version > 0)
);
SELECT kernel.track_table('public_forms.forms');
SELECT kernel.guard_settings('public_forms.forms');

-- What belongs to one environment, and not to the settings: a form comes closed wherever
-- its settings go, and a production can close it at once, whatever is locked. Without a
-- row, it is closed.
CREATE TABLE public_forms.openings (
    -- That of the form, that may be gone since.
    id      uuid PRIMARY KEY,
    open    boolean NOT NULL,
    -- The sites that can show it in one of their pages: ["https://www.example.com"].
    sites   jsonb NOT NULL CHECK (jsonb_typeof(sites) = 'array')
);
SELECT kernel.track_table('public_forms.openings');

-- What became of each deposit that was done, for the page of its form.
CREATE TABLE public_forms.deposits (
    -- Id of its message, in kernel.incoming.
    event_id  uuid PRIMARY KEY,
    form_id   uuid NOT NULL,
    record_id uuid NOT NULL,
    created   boolean NOT NULL,
    -- How many empty fields it filled in, in a record that was there.
    filled    int NOT NULL,
    -- The archived records that are the same one, and the others that look like it.
    archived  uuid[] NOT NULL,
    alike     uuid[] NOT NULL,
    -- The event that it sent, until what it says goes with the message.
    sent      uuid
);
CREATE INDEX deposits_sent_idx ON public_forms.deposits (event_id) WHERE sent IS NOT NULL;

-- Each page that was sent, so that it is kept once. Only for as long as it can be sent.
CREATE TABLE public_forms.pages (
    id      uuid PRIMARY KEY,
    sent_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX pages_sent_idx ON public_forms.pages (sent_at);

-- What goes away with its module or its object is archived with them.
CREATE FUNCTION public_forms.is_live(module text, object text) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT NOT schemas.is_archived('m_' || module || '.') AND NOT schemas.is_archived(object)
$$;
