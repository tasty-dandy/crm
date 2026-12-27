-- Two labels that only differ by case, accents or spaces are the same name.
CREATE FUNCTION schemas.plain_label(label text) RETURNS text
LANGUAGE sql IMMUTABLE
AS $$
    SELECT regexp_replace(
        lower(regexp_replace(normalize(btrim(label), NFD), '[\u0300-\u036f]', '', 'g')),
        '\s+', ' ', 'g')
$$;
