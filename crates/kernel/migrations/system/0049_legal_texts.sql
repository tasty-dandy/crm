-- The terms of use and the legal notice: one set for the whole CRM, whose administrator
-- writes them. Nothing is shown to anyone before a first version is published.

-- Who runs the CRM: placed in the texts. What is missing keeps a text that needs it from
-- being published.
CREATE TABLE system.publisher (
    single       boolean PRIMARY KEY DEFAULT true CHECK (single),
    company      text,
    address      text,
    registration text,
    director     text,
    contact      text,
    host         text,
    host_address text,
    data_country text,
    jurisdiction text
);
INSERT INTO system.publisher DEFAULT VALUES;

-- `revision` changes with the draft and with what is placed in it: whoever publishes tells
-- the one they saw. The row is also held by those who publish, and by those who accept.
CREATE TABLE system.legal_documents (
    document text PRIMARY KEY CHECK (document IN ('terms', 'notice')),
    revision integer NOT NULL DEFAULT 1
);
INSERT INTO system.legal_documents (document) VALUES ('terms'), ('notice');

-- Drafts. Without one in French, that of the CRM. Without one in another language, the
-- French one is shown.
CREATE TABLE system.legal_drafts (
    document text NOT NULL REFERENCES system.legal_documents (document),
    language text NOT NULL,
    body     text NOT NULL,
    PRIMARY KEY (document, language)
);

-- `texts`: the body by language, with what it names already filled in.
CREATE TABLE system.legal_versions (
    document     text NOT NULL REFERENCES system.legal_documents (document),
    number       integer NOT NULL CHECK (number > 0),
    -- Everyone has to accept it, even those who accepted one before.
    asks         boolean NOT NULL,
    texts        jsonb NOT NULL CHECK (texts ? 'fr'),
    published_by uuid NOT NULL REFERENCES system.users (id),
    published_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (document, number),
    CHECK (document = 'terms' OR NOT asks),
    CHECK (document <> 'terms' OR number > 1 OR asks)
);
SELECT system.make_append_only('system.legal_versions');

-- The proof. An account that has one cannot be deleted: it would take the proof with it.
CREATE TABLE system.legal_acceptances (
    user_id     uuid NOT NULL REFERENCES system.users (id),
    document    text NOT NULL DEFAULT 'terms' CHECK (document = 'terms'),
    number      integer NOT NULL,
    -- That of the text that the person was shown.
    language    text NOT NULL,
    accepted_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, number),
    FOREIGN KEY (document, number) REFERENCES system.legal_versions (document, number)
);
SELECT system.make_append_only('system.legal_acceptances');

-- Whether someone still has to accept the last version that asked for it. Read at each
-- request of a session.
CREATE FUNCTION system.owes_terms(person uuid) RETURNS boolean
LANGUAGE sql STABLE
AS $$
    SELECT COALESCE(
        (SELECT max(number) FROM system.legal_versions WHERE document = 'terms' AND asks)
        > COALESCE((SELECT max(number) FROM system.legal_acceptances WHERE user_id = person), 0),
        false)
$$;

-- The addresses of both texts.
CREATE OR REPLACE FUNCTION system.is_reserved_slug(slug text) RETURNS boolean
LANGUAGE sql IMMUTABLE
AS $$
    SELECT slug IN ('admin', 'administration', 'aide', 'api', 'assets', 'autoriser', 'compte',
                    'conditions-utilisation', 'connexion', 'crm', 'health', 'inscription',
                    'invitation', 'login', 'ma-connexion', 'mentions-legales', 'mot-de-passe',
                    'relais', 'static', 'support', 'www')
$$;
