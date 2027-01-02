-- The views for reports read it, for people who may read nothing but these views.
ALTER FUNCTION schemas.values_below(text, text[])
    SECURITY DEFINER SET search_path = pg_catalog, pg_temp;
