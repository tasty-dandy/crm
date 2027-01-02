-- What the tenant asked to be done with a message: a transaction of one of its modules
-- writes it in their tables. It is done just after the message is kept, in the order that
-- they came.
ALTER TABLE kernel.incoming
    -- It is still to be done, at that time at the soonest. NULL for the messages that
    -- nothing was waiting for when they came, those received before this included.
    ADD process_at timestamptz,
    -- Whoever does it now, and until when nobody else does.
    ADD taken_by uuid,
    ADD taken_until timestamptz,
    -- When it was done, in the same transaction as what it wrote.
    ADD processed_at timestamptz,
    ADD CHECK (process_at IS NULL OR error IS NULL),
    ADD CHECK ((taken_by IS NULL) = (taken_until IS NULL)),
    ADD CHECK (taken_by IS NULL OR process_at IS NOT NULL);
CREATE INDEX incoming_process_idx ON kernel.incoming (received_at, event_id)
    WHERE process_at IS NOT NULL;
