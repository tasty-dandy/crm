-- How a service says who it is, and where its messages say what they are. Its address and
-- its secret are not here: they belong to the environment, and never leave it.
ALTER TABLE webhooks.services
    -- Who sends: a key chosen here, `boutique-paris`. One sender for a service.
    ADD sender        text,
    -- What the messages say of their contract, for good: the service can change its name.
    ADD contract_key  text,
    -- Where the name of the method is: a `field` at the top of the message, or a `header`.
    ADD method_source text NOT NULL DEFAULT 'field' CHECK (method_source IN ('field', 'header')),
    ADD method_name   text NOT NULL DEFAULT '_type' CHECK (method_name <> ''),
    -- See the type Proof of the module. Never a secret.
    ADD proof         jsonb NOT NULL DEFAULT '{"kind": "hmac", "algorithm": "sha256",
        "signed": "body", "separator": ".", "encoding": "hex", "header": "X-Signature",
        "prefix": "", "timestamp_header": "X-Timestamp"}'
        CHECK (jsonb_typeof(proof) = 'object');

-- Those that are there already get keys from their names, as `upgrade` does in `keys.rs`
-- for the former versions of the settings.
WITH plain AS (
    SELECT id, replace(replace(replace(translate(lower(name),
        'àáâãäåçèéêëìíîïñòóôõöùúûüýÿ', 'aaaaaaceeeeiiiinooooouuuuyy'),
        'œ', 'oe'), 'æ', 'ae'), 'ß', 'ss') AS name
    FROM webhooks.services
), keys AS (
    SELECT id, COALESCE(NULLIF(trim(BOTH '-' FROM left(
        trim(BOTH '-' FROM regexp_replace(name, '[^a-z0-9]+', '-', 'g')), 40)), ''), 'service') AS key
    FROM plain
), own AS (
    SELECT id, CASE WHEN row_number() OVER (PARTITION BY key ORDER BY id) = 1 THEN key
                    ELSE key || '-' || right(id::text, 12) END AS key
    FROM keys
)
UPDATE webhooks.services s SET sender = own.key, contract_key = own.key
FROM own WHERE own.id = s.id;

ALTER TABLE webhooks.services
    ALTER sender SET NOT NULL,
    ALTER contract_key SET NOT NULL,
    ADD CHECK (sender ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(sender) <= 60),
    ADD CHECK (contract_key ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(contract_key) <= 60);
CREATE UNIQUE INDEX services_sender_idx ON webhooks.services (sender);
CREATE UNIQUE INDEX services_contract_key_idx ON webhooks.services (contract_key);

-- The keys that a service no longer has, because it is gone or has another one. Messages
-- still bear them: no other service ever gets them.
CREATE TABLE webhooks.former_keys (
    id         uuid PRIMARY KEY,
    kind       text NOT NULL CHECK (kind IN ('sender', 'contract')),
    key        text NOT NULL,
    -- It can have it again. It may be gone.
    service_id uuid NOT NULL,
    UNIQUE (kind, key)
);
SELECT kernel.track_table('webhooks.former_keys');
SELECT kernel.guard_settings('webhooks.former_keys');
