-- Codes of the currencies that the company works in, and the one of reference. NULL as long
-- as nobody chose any: it is then the main one of its country of reference. The program
-- checks that they exist, in the system database.
ALTER TABLE kernel.settings
    ADD currencies text[],
    ADD currency   text,
    ADD CONSTRAINT settings_currency_check CHECK (
        CASE WHEN currencies IS NULL THEN currency IS NULL
             ELSE currency IS NOT NULL AND currency = ANY (currencies) END);
