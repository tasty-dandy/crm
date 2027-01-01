-- How the CRM knew which version of its contract a message follows, for a service that
-- takes several. NULL when there was nothing to choose.
ALTER TABLE kernel.incoming
    ADD version_from text CHECK (version_from IN ('said', 'alone', 'fields', 'policy'));
-- The last message of each version, and what is left of it in error.
CREATE INDEX incoming_version_idx
    ON kernel.incoming (service_id, contract_version, received_at);
