//! What Snowflake is asked, in its SQL.
//!
//! The names are those of the feed, in capitals: that is how Snowflake reads a name without
//! quotes, so `SELECT name FROM account` works there.
//!
//! Each table is made apart, then takes the place of the former one at once: whoever reads
//! never sees half of it. They are « transient », so Snowflake keeps no copy of what was
//! erased.

use crm_kernel::snowflake::Place;

use crate::tables::{Table, Type};

/// The script of the administrator of Snowflake. Everything of the CRM has its own place
/// there, and the CRM can do nothing elsewhere.
pub fn script(place: &Place, public_key: &str) -> String {
    let Place {
        username,
        role,
        warehouse,
        database,
        schema,
        ..
    } = place;
    format!(
        "USE ROLE ACCOUNTADMIN;
CREATE WAREHOUSE IF NOT EXISTS {warehouse} WAREHOUSE_SIZE = XSMALL AUTO_SUSPEND = 60 AUTO_RESUME = TRUE INITIALLY_SUSPENDED = TRUE;
CREATE DATABASE IF NOT EXISTS {database};
CREATE TRANSIENT SCHEMA IF NOT EXISTS {database}.{schema} DATA_RETENTION_TIME_IN_DAYS = 0;
CREATE ROLE IF NOT EXISTS {role};
GRANT USAGE ON WAREHOUSE {warehouse} TO ROLE {role};
GRANT USAGE ON DATABASE {database} TO ROLE {role};
GRANT USAGE, CREATE TABLE ON SCHEMA {database}.{schema} TO ROLE {role};
CREATE USER IF NOT EXISTS {username} TYPE = SERVICE DEFAULT_ROLE = {role} DEFAULT_WAREHOUSE = {warehouse};
ALTER USER {username} SET RSA_PUBLIC_KEY = '{public_key}';
GRANT ROLE {role} TO USER {username};
CREATE ROLE IF NOT EXISTS {role}_READER;
GRANT USAGE ON DATABASE {database} TO ROLE {role}_READER;
GRANT USAGE ON SCHEMA {database}.{schema} TO ROLE {role}_READER;
GRANT SELECT ON FUTURE TABLES IN SCHEMA {database}.{schema} TO ROLE {role}_READER;
GRANT ROLE {role}_READER TO ROLE SYSADMIN;
ALTER ACCOUNT SET ALLOW_BIND_VALUES_ACCESS = FALSE;
"
    )
}

/// What a table is called there.
pub fn name_of(table: &Table) -> String {
    table.name.to_ascii_uppercase()
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Of a table that is being made. No table of the CRM has such a name.
fn apart(name: &str) -> String {
    quoted(&format!("~{name}"))
}

fn kind(kind: Type) -> &'static str {
    match kind {
        Type::Text | Type::Id => "VARCHAR",
        Type::Number => "NUMBER(38, 10)",
        Type::Integer => "NUMBER(38, 0)",
        Type::Boolean => "BOOLEAN",
        Type::Date => "DATE",
        Type::Moment => "TIMESTAMP_TZ",
    }
}

pub fn create(table: &Table) -> String {
    let columns = table.columns.iter().map(|column| {
        let name = quoted(&column.name.to_ascii_uppercase());
        format!("{name} {}", kind(column.kind))
    });
    format!(
        "CREATE OR REPLACE TRANSIENT TABLE {} ({})",
        apart(&name_of(table)),
        columns.collect::<Vec<_>>().join(", ")
    )
}

/// The rows are in the only `?`: a list in JSON, with the names of the feed.
pub fn insert(table: &Table) -> String {
    let values = table.columns.iter().map(|column| {
        let (key, kind) = (quoted(&column.name), kind(column.kind));
        format!("r.value:{key}::{kind}")
    });
    format!(
        "INSERT INTO {} SELECT {} FROM TABLE(FLATTEN(INPUT => PARSE_JSON(?))) r",
        apart(&name_of(table)),
        values.collect::<Vec<_>>().join(", ")
    )
}

/// Before the first time. Only a table that replaces none takes the rights that the script gives
/// beforehand on those to come: the next ones then copy them.
pub fn prepare(name: &str) -> String {
    format!(
        "CREATE TRANSIENT TABLE IF NOT EXISTS {} (\"ID\" VARCHAR)",
        quoted(name)
    )
}

/// Takes the place of the former one. Those who could read it still can.
pub fn replace(name: &str) -> String {
    format!(
        "CREATE OR REPLACE TRANSIENT TABLE {} COPY GRANTS AS SELECT * FROM {}",
        quoted(name),
        apart(name)
    )
}

pub fn drop_apart(name: &str) -> String {
    format!("DROP TABLE IF EXISTS {}", apart(name))
}

pub fn drop(name: &str) -> String {
    format!("DROP TABLE IF EXISTS {}", quoted(name))
}

/// All that sending takes, without any data.
pub const TRY: [(&str, Option<&str>); 3] = [
    (
        "CREATE OR REPLACE TRANSIENT TABLE \"~~TRY\" (\"ID\" VARCHAR)",
        None,
    ),
    (
        "INSERT INTO \"~~TRY\" SELECT r.value:\"id\"::VARCHAR \
         FROM TABLE(FLATTEN(INPUT => PARSE_JSON(?))) r",
        Some("[{\"id\":\"1\"}]"),
    ),
    ("DROP TABLE IF EXISTS \"~~TRY\"", None),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::sample;

    #[test]
    fn a_table_has_the_names_of_the_feed_in_capitals() {
        let table = sample();
        assert!(create(&table).starts_with(
            "CREATE OR REPLACE TRANSIENT TABLE \"~ACCOUNT\" (\"ID\" VARCHAR, \"NAME\" VARCHAR"
        ));
        let insert = insert(&table);
        assert!(insert.contains("SELECT r.value:\"id\"::VARCHAR, r.value:\"name\"::VARCHAR"));
        assert_eq!(insert.matches('?').count(), 1);
        assert_eq!(
            replace("ACCOUNT"),
            "CREATE OR REPLACE TRANSIENT TABLE \"ACCOUNT\" COPY GRANTS AS SELECT * FROM \"~ACCOUNT\""
        );
    }

    #[test]
    fn a_name_cannot_end_its_quotes() {
        assert_eq!(drop("A\" B"), "DROP TABLE IF EXISTS \"A\"\" B\"");
    }
}
