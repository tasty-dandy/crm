-- The program that started for the person, and its name on that day: its connection is in the
-- base of the copy, and the history is read from that of the production.
ALTER TABLE system.settings_batches
    ADD connection_id   uuid DEFAULT system.current_connection(),
    ADD connection_name text;
