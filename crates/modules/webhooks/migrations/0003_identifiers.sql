-- How to work out what each message is about, by the name of its method:
-- {"commande.creee": {"expression": "$.numero", "shorten": false, "personal": false}}.
-- A method that is not there has no identifier. `personal` is worked out by the program
-- each time the service is saved, from its contract and its marks.
ALTER TABLE webhooks.services
    ADD identifiers jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(identifiers) = 'object');
