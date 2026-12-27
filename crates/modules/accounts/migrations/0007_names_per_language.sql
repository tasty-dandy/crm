-- Names have one version per language: {"fr": "Livraison", "en": "Delivery"}.
-- Types that still bear their first name get it in every language.
CREATE FUNCTION accounts.first_address_types()
RETURNS TABLE (key text, labels jsonb, "position" int)
LANGUAGE sql IMMUTABLE
AS $$
    VALUES
        ('billing', '{"fr": "Facturation", "en": "Billing", "es": "Facturación",
                      "de": "Rechnung", "it": "Fatturazione"}'::jsonb, 0),
        ('shipping', '{"fr": "Livraison", "en": "Delivery", "es": "Entrega",
                       "de": "Lieferung", "it": "Consegna"}', 1),
        ('other', '{"fr": "Autre", "en": "Other", "es": "Otra",
                    "de": "Sonstige", "it": "Altro"}', 2)
$$;
CREATE FUNCTION accounts.named_type(key text, label text) RETURNS jsonb
LANGUAGE sql IMMUTABLE
AS $$
    SELECT COALESCE(
        (SELECT f.labels FROM accounts.first_address_types() f
         WHERE f.key = named_type.key AND f.labels ->> 'fr' = label),
        jsonb_build_object('fr', label))
$$;
ALTER TABLE accounts.address_types
    ALTER COLUMN label TYPE jsonb USING accounts.named_type(key, label);
ALTER TABLE accounts.address_types RENAME COLUMN label TO labels;
DROP FUNCTION accounts.named_type(text, text);

CREATE OR REPLACE FUNCTION accounts.add_first_address_types(tenant uuid) RETURNS void
LANGUAGE sql
AS $$
    INSERT INTO accounts.address_types (tenant_id, key, labels, position)
    SELECT tenant, f.key, f.labels, f."position" FROM accounts.first_address_types() f;
$$;
