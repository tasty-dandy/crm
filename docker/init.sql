-- The application must not connect as a superuser: superusers bypass tenant
-- isolation. CREATEDB is needed as each company has its own database, and
-- CREATEROLE as each person who makes reports has an account of their own.
CREATE ROLE crm LOGIN PASSWORD 'crm' CREATEDB CREATEROLE;
CREATE DATABASE crm OWNER crm;
-- Those accounts only enter the database of their company.
REVOKE ALL ON DATABASE postgres, template1 FROM PUBLIC;
GRANT CONNECT ON DATABASE postgres TO crm;
