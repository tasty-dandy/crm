-- How a text is to be written, e.g. a contract number. Several properties can
-- have the same one.
CREATE TABLE schemas.norms (
    id       uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    -- Starts with the name of its module, e.g. "schemas.siren". There is no dot
    -- in that of one that the tenant made.
    key      text NOT NULL UNIQUE,
    -- None for one that the tenant made.
    module   text,
    -- One version per language: {"fr": "Numéro de contrat"}.
    labels   jsonb NOT NULL,
    -- A regular expression for the whole value. NULL for what the code checks.
    pattern  text,
    -- A value that respects it, shown to those who type one.
    example  text NOT NULL,
    -- What to tell when a value is refused, one version per language.
    messages jsonb NOT NULL,
    CHECK (module IS NOT NULL OR pattern IS NOT NULL),
    CONSTRAINT norms_key_check CHECK (CASE
        WHEN module IS NULL THEN key ~ '^[a-z0-9_]+$'
        ELSE starts_with(key, module || '.')
    END)
);
SELECT kernel.track_table('schemas.norms');

INSERT INTO schemas.norms (key, module, example, labels, messages) VALUES
    ('schemas.email', 'schemas', 'claire@example.com',
     '{"fr": "E-mail", "en": "Email", "es": "Correo electrónico", "de": "E-Mail",
       "it": "E-mail"}',
     '{"fr": "Cette adresse e-mail n''est pas valide.",
       "en": "This email address is not valid.",
       "es": "Esta dirección de correo electrónico no es válida.",
       "de": "Diese E-Mail-Adresse ist ungültig.",
       "it": "Questo indirizzo e-mail non è valido."}'),
    ('schemas.website', 'schemas', 'https://www.example.com',
     '{"fr": "Adresse web", "en": "Web address", "es": "Dirección web", "de": "Webadresse",
       "it": "Indirizzo web"}',
     '{"fr": "Cette adresse web n''est pas valide.",
       "en": "This web address is not valid.",
       "es": "Esta dirección web no es válida.",
       "de": "Diese Webadresse ist ungültig.",
       "it": "Questo indirizzo web non è valido."}'),
    ('schemas.siren', 'schemas', '732 829 320',
     '{"fr": "SIREN", "en": "SIREN", "es": "SIREN", "de": "SIREN", "it": "SIREN"}',
     '{"fr": "Ce SIREN n''est pas valide : il a 9 chiffres, dont un de contrôle.",
       "en": "This SIREN is not valid: it has 9 digits, one of them a check digit.",
       "es": "Este SIREN no es válido: tiene 9 cifras, una de ellas de control.",
       "de": "Diese SIREN ist ungültig: Sie hat 9 Ziffern, davon eine Prüfziffer.",
       "it": "Questo SIREN non è valido: ha 9 cifre, di cui una di controllo."}'),
    ('schemas.siret', 'schemas', '732 829 320 00074',
     '{"fr": "SIRET", "en": "SIRET", "es": "SIRET", "de": "SIRET", "it": "SIRET"}',
     '{"fr": "Ce SIRET n''est pas valide : il a 14 chiffres, dont un de contrôle.",
       "en": "This SIRET is not valid: it has 14 digits, one of them a check digit.",
       "es": "Este SIRET no es válido: tiene 14 cifras, una de ellas de control.",
       "de": "Diese SIRET ist ungültig: Sie hat 14 Ziffern, davon eine Prüfziffer.",
       "it": "Questo SIRET non è valido: ha 14 cifre, di cui una di controllo."}'),
    ('schemas.iban', 'schemas', 'FR14 2004 1010 0505 0001 3M02 606',
     '{"fr": "IBAN", "en": "IBAN", "es": "IBAN", "de": "IBAN", "it": "IBAN"}',
     '{"fr": "Cet IBAN n''est pas valide. Vérifiez qu''il est complet.",
       "en": "This IBAN is not valid. Check that it is complete.",
       "es": "Este IBAN no es válido. Compruebe que está completo.",
       "de": "Diese IBAN ist ungültig. Prüfen Sie, ob sie vollständig ist.",
       "it": "Questo IBAN non è valido. Verifichi che sia completo."}'),
    ('schemas.vat_number', 'schemas', 'FR83 404 833 048',
     '{"fr": "Numéro de TVA européen", "en": "European VAT number",
       "es": "Número de IVA europeo", "de": "Europäische USt-IdNr.",
       "it": "Partita IVA europea"}',
     '{"fr": "Ce numéro de TVA n''est pas valide. Il commence par les deux lettres du pays.",
       "en": "This VAT number is not valid. It starts with the two letters of the country.",
       "es": "Este número de IVA no es válido. Empieza por las dos letras del país.",
       "de": "Diese USt-IdNr. ist ungültig. Sie beginnt mit den zwei Buchstaben des Landes.",
       "it": "Questa partita IVA non è valida. Inizia con le due lettere del Paese."}');

-- Refused while the settings of the tenant are locked.
SELECT kernel.guard_settings('schemas.norms');

-- Nothing here refuses a value in the records: those from before stay, and the
-- code only checks what someone changes.
ALTER TABLE schemas.fields
    ADD COLUMN norm text
        CONSTRAINT fields_norm_fkey REFERENCES schemas.norms (key) DEFERRABLE,
    -- For a number, a number. For a date, "2026-01-31", or "today" for the day
    -- when it is typed.
    ADD COLUMN minimum jsonb,
    ADD COLUMN maximum jsonb,
    ADD CONSTRAINT fields_norm_check CHECK (norm IS NULL OR type = 'text'),
    ADD CONSTRAINT fields_limits_check CHECK (CASE type
        WHEN 'number' THEN COALESCE(jsonb_typeof(minimum), 'number') = 'number'
            AND COALESCE(jsonb_typeof(maximum), 'number') = 'number'
        WHEN 'date' THEN COALESCE(jsonb_typeof(minimum), 'string') = 'string'
            AND COALESCE(jsonb_typeof(maximum), 'string') = 'string'
        ELSE minimum IS NULL AND maximum IS NULL
    END);

-- A key for a norm of the tenant, made from a name.
CREATE FUNCTION schemas.new_norm_key(name text) RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    base text := COALESCE(schemas.plain_key(name), 'norm');
    found text := base;
    n int := 1;
BEGIN
    WHILE EXISTS (SELECT FROM schemas.norms WHERE key = found) LOOP
        n := n + 1;
        found := base || '_' || n;
    END LOOP;
    RETURN found;
END
$$;
