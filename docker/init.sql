-- The application must not connect as a superuser: superusers bypass tenant
-- isolation. CREATEDB is needed as each company has its own database.
CREATE ROLE crm LOGIN PASSWORD 'crm' CREATEDB;
CREATE DATABASE crm OWNER crm;
