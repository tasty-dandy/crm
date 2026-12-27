-- The application must not connect as a superuser: superusers bypass tenant
-- isolation. CREATEDB is only needed to run the tests.
CREATE ROLE crm LOGIN PASSWORD 'crm' CREATEDB;
CREATE DATABASE crm OWNER crm;
