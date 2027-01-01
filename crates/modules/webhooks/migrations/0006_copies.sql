-- A service can start with what another one has for the same contract. It is a copy: what
-- changes in one changes nothing in the other.
ALTER TABLE webhooks.versions
    -- The service whose transactions are still to be copied here, by someone who may. It
    -- may be gone since.
    ADD transactions_from uuid,
    -- What the contract said where the transactions were copied from, when it is not the
    -- same: someone looks at them again.
    ADD copied_contract uuid REFERENCES webhooks.contracts (id) DEFERRABLE;
CREATE INDEX versions_copied_contract_idx ON webhooks.versions (copied_contract);
