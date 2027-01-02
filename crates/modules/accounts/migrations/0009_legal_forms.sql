-- What a company is called with, and that says nothing of who it is: « SARL Brasserie du Quai »
-- is « Brasserie du Quai ». For the duplicate rules, that ignore these words. No record has one.
INSERT INTO schemas.lists (key, module, labels) VALUES
    ('accounts.legal_forms', 'accounts',
     '{"fr": "Formes juridiques", "en": "Legal forms", "es": "Formas jurídicas",
       "de": "Rechtsformen", "it": "Forme giuridiche"}');

-- The same ids everywhere: a tenant and its copies have the same settings.
INSERT INTO schemas.list_values (id, list, key, labels, position)
SELECT md5('accounts.legal_forms:' || lower(name))::uuid, 'accounts.legal_forms', lower(name),
    jsonb_build_object('fr', name, 'en', name, 'es', name, 'de', name, 'it', name), rank - 1
FROM unnest('{SARL,SAS,SASU,SA,EURL,SCI,SNC,SCOP,GmbH,AG,KG,OHG,UG,SRL,SpA,SL,SLU,Ltd,PLC,LLC,Inc,BV,NV}'::text[])
    WITH ORDINALITY n (name, rank);
