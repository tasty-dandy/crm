-- Someone who asked not to be recognised any more: when it was done, and by whom, as the
-- journal tells it. Their record stays, and never changes again.
ALTER TABLE contacts.contacts ADD anonymised_at timestamptz, ADD anonymised_by text;
CREATE TRIGGER refuse_anonymised BEFORE UPDATE OR DELETE ON contacts.contacts
    FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised();
CREATE TRIGGER refuse_anonymised BEFORE INSERT OR UPDATE OR DELETE ON contacts.emails
    FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised('contacts.contacts', 'contact_id');
CREATE TRIGGER refuse_anonymised BEFORE INSERT OR UPDATE OR DELETE ON contacts.phones
    FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised('contacts.contacts', 'contact_id');
CREATE TRIGGER refuse_anonymised BEFORE INSERT OR UPDATE OR DELETE ON contacts.links
    FOR EACH ROW EXECUTE FUNCTION kernel.refuse_anonymised('contacts.contacts', 'contact_id');
