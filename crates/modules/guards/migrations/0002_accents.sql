-- Texts as schemas.plain_label gives them, but with their accents. A letter and
-- its accent are taken apart to be put in lowercase whatever the locale, then
-- together: « e » is not a part of « é ».
CREATE FUNCTION guards.accented_text(value text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT normalize(regexp_replace(
        lower(normalize(btrim(value), NFD)), '\s+', ' ', 'g'), NFC)
$$;

-- With their accents and their capital letters.
CREATE FUNCTION guards.exact_text(value text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT normalize(regexp_replace(btrim(value), '\s+', ' ', 'g'), NFC)
$$;
