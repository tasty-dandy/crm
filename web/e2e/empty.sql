-- Creates the database :name again, without those the CRM had made next to it.
SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)', datname)
FROM pg_database
WHERE datname = :'name'
   OR starts_with(shobj_description(oid, 'pg_database'), concat('crm ', :'name', ' ')) \gexec
CREATE DATABASE :"name";
