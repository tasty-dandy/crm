//! The same tables as views of the database, for the tools for reports that speak SQL: those
//! that a program reads through [`serving`](crate::serving), with the same names and the same
//! conditions.
//!
//! They are the same for everyone. Who reads them is known by the account that they have in
//! the database, and the SQL asks what this person may see each time that it runs: see
//! [`crm_kernel::report_readers`].
//!
//! They are made again when a setting changes. What changes a table takes them away first, as
//! PostgreSQL keeps a table as it is for as long as a view reads it.

use std::collections::{BTreeSet, HashSet};

use crm_guards::{Catalogue, Conditions};
use crm_kernel::report_readers::{self, SCHEMA};
use crm_kernel::{Error, Result, TenantTx, events};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;

use crate::exposure::{Exposed, exposed};
use crate::options::Wishes;
use crate::reading::Reader;
use crate::refused::Refused;
use crate::tables::{self, Kind, Table};
use crate::views;

/// Longest name that the database keeps whole.
const MAX_NAME: usize = 63;
/// To change when the same settings make other rights, that the text of the views does not
/// tell.
const VERSION: u32 = 1;

/// The name of a table or of a column here: that of the other programs, unless it is too long.
pub fn short(name: &str) -> String {
    if name.len() <= MAX_NAME {
        return name.to_owned();
    }
    let mark = Sha256::digest(name);
    let mark: String = mark[..4].iter().map(|byte| format!("{byte:02x}")).collect();
    // Names are made of plain letters.
    format!("{}_{mark}", &name[..MAX_NAME - mark.len() - 1])
}

/// Right before something is saved.
pub async fn settle(tx: &mut TenantTx) -> Result<()> {
    match tx.changes_settings().await? {
        true => make(tx).await,
        false => Ok(()),
    }
}

/// Makes them if something took them away without making them again: another version of the
/// settings, a backup that was put back, or a new version of the program.
pub async fn work(tx: &mut TenantTx) -> Result<bool> {
    if report_readers::are_made(tx, None).await? && is_of_this_program(tx).await? {
        return Ok(false);
    }
    make(tx).await?;
    Ok(true)
}

/// The comment on the schema starts with that of the program that made the views.
fn program() -> String {
    format!("{VERSION}/{}", env!("CARGO_PKG_VERSION"))
}

async fn is_of_this_program(tx: &mut TenantTx) -> Result<bool> {
    let sql = format!(
        "SELECT COALESCE(starts_with(obj_description(to_regnamespace('{SCHEMA}'), 'pg_namespace'),
                                     $1 || ' '), false)"
    );
    let same = sqlx::query_scalar(AssertSqlSafe(sql)).bind(program());
    Ok(same.fetch_one(tx.conn()).await?)
}

/// Makes them all again, unless they are already so.
async fn make(tx: &mut TenantTx) -> Result<()> {
    // One program at a time, until the end of the transaction.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('crm.reports', 0))")
        .execute(tx.conn())
        .await?;
    // What is exposed does not depend on who changes the settings.
    let looking = events::look_as_them(tx);
    let statements = statements(tx).await;
    looking.over(tx);
    let statements = statements?;
    let mark = Sha256::digest(statements.join("\n"));
    let mark: String = mark.iter().map(|byte| format!("{byte:02x}")).collect();
    let mark = format!("{} {mark}", program());
    if report_readers::are_made(tx, Some(&mark)).await? {
        return Ok(());
    }
    let whole = format!(
        "SELECT kernel.drop_reports();
         CREATE SCHEMA {SCHEMA};
         COMMENT ON SCHEMA {SCHEMA} IS '{mark}';
         {}",
        statements.join(";\n")
    );
    if let Err(error) = attempt(tx, &whole).await? {
        // Nobody is kept from changing a setting because a report cannot have a table.
        tracing::error!(%error, tenant = %tx.tenant_id(), "a view for reports cannot be made");
        let bare = format!(
            "SELECT kernel.drop_reports(); CREATE SCHEMA {SCHEMA};
             COMMENT ON SCHEMA {SCHEMA} IS '{mark}'"
        );
        attempt(tx, &bare).await??;
        for statement in &statements {
            if let Err(error) = attempt(tx, statement).await? {
                tracing::error!(%error, %statement, "this view for reports is not there");
            }
        }
    }
    report_readers::open_views(tx.conn()).await
}

/// Undone if it fails, and nothing else with it.
async fn attempt(tx: &mut TenantTx, sql: &str) -> Result<std::result::Result<(), sqlx::Error>> {
    sqlx::raw_sql("SAVEPOINT reports")
        .execute(tx.conn())
        .await?;
    let done = sqlx::raw_sql(AssertSqlSafe(sql.to_owned()))
        .execute(tx.conn())
        .await;
    let end = match done {
        Ok(_) => "RELEASE SAVEPOINT reports",
        Err(_) => "ROLLBACK TO SAVEPOINT reports; RELEASE SAVEPOINT reports",
    };
    sqlx::raw_sql(end).execute(tx.conn()).await?;
    Ok(done.map(drop))
}

/// What makes them, in order. Whoever asks has every right.
async fn statements(tx: &mut TenantTx) -> Result<Vec<String>> {
    let any: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM feed.exposed_objects) OR EXISTS (SELECT FROM feed.views)",
    )
    .fetch_one(tx.conn())
    .await?;
    if !any {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load(tx).await?.for_readers();
    let all = tables::all(tx).await?;
    let prepared = views::tables(tx, &all, &catalogue).await?;
    let chosen = Exposed::read(tx).await?;
    let ctx = tx.context().clone();
    let tables = exposed(all, prepared, &chosen, &ctx);
    let guards: Vec<_> = tables.iter().filter_map(|one| one.guard.clone()).collect();
    let conditions = Conditions::load(tx, &ctx, &catalogue, &guards, 1).await?;
    let apart = crm_schemas::rights_apart(tx).await?;
    let reader = Reader {
        tables: &tables,
        catalogue: &catalogue,
        conditions,
        wishes: Wishes {
            page: 0,
            exact: false,
        },
    };
    let mut made = Vec::new();
    for table in &tables {
        match select(&reader, table, &apart) {
            Ok(sql) => made.push((short(&table.name), sql)),
            // Its guard is of no use any more: as for the other programs, rather nothing than
            // too much.
            Err(error) => tracing::warn!(%error, table = %table.name, "a view has no guard"),
        }
    }
    let mut statements: Vec<_> = (catalogue.with_owners())
        .map(report_readers::open_sql)
        .collect();
    statements.sort();
    let mut taken = HashSet::new();
    for (name, sql) in made {
        if taken.insert(name.clone()) {
            let sql = reader.conditions.with_values(&sql);
            statements.push(format!(
                "CREATE VIEW {SCHEMA}.\"{name}\" WITH (security_barrier) AS {sql}"
            ));
        }
    }
    Ok(statements)
}

/// How a row is called in the SQL.
const ROW: &str = "t_";

/// The rows of a table that whoever reads sees.
fn select(reader: &Reader<'_>, table: &Table, apart: &[(String, String)]) -> Result<String> {
    let columns = table.columns.iter().map(|column| {
        let sql = column.sql.replace('#', ROW);
        format!("{sql} AS \"{}\"", short(&column.name))
    });
    let columns: Vec<_> = columns.collect();
    let (from, mut conditions) = read(reader, table, apart)?;
    if table.kind == Kind::List {
        conditions.push(leads_to(reader, table, apart));
    }
    Ok(format!(
        "SELECT {} FROM {from} WHERE {}",
        columns.join(", "),
        conditions.join(" AND ")
    ))
}

/// Where a table is read, and the conditions for its rows.
fn read(
    reader: &Reader<'_>,
    table: &Table,
    apart: &[(String, String)],
) -> Result<(String, Vec<String>)> {
    let from = table.from.replace('#', ROW);
    let conditions = reader.conditions(table, ROW);
    let mut conditions = conditions.map_err(|refused| match refused {
        Refused::By(error) => error,
        Refused::Told { message, .. } => Error::Internal(message),
    })?;
    // What does not follow the rights of its record, even if only a guard reads it.
    let sql = format!("{from} {}", conditions.join(" "));
    let rights = apart.iter().filter(|(name, _)| has_name(&sql, name));
    let rights: BTreeSet<_> = rights
        .map(|(_, right)| report_readers::allowed(right))
        .collect();
    conditions.extend(rights);
    Ok((from, conditions))
}

/// A list is only there for who may see a table that has its values.
fn leads_to(reader: &Reader<'_>, list: &Table, apart: &[(String, String)]) -> String {
    let uses = |table: &&Table| {
        let mut links = table
            .columns
            .iter()
            .filter_map(|column| column.link.as_ref());
        table.name != list.name && links.any(|link| link.table == list.name)
    };
    let ways = reader.tables.iter().filter(uses).map(|table| {
        let own = apart.iter().filter(|(name, _)| has_name(&table.from, name));
        let own = own.map(|(_, right)| report_readers::allowed(right));
        let all = [report_readers::allowed(table.read.name())]
            .into_iter()
            .chain(own);
        format!(
            "({})",
            all.collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(" AND ")
        )
    });
    let ways: BTreeSet<_> = ways.collect();
    match ways.is_empty() {
        true => "false".to_owned(),
        false => format!("({})", ways.into_iter().collect::<Vec<_>>().join(" OR ")),
    }
}

/// Whether the SQL names this table, and not one whose name starts the same way.
fn has_name(sql: &str, name: &str) -> bool {
    let in_name = |one: char| one.is_ascii_alphanumeric() || one == '_';
    sql.match_indices(name).any(|(at, _)| {
        let (before, after) = (&sql[..at], &sql[at + name.len()..]);
        !before.ends_with(in_name) && !after.starts_with(in_name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_and_stays_apart() {
        assert_eq!(short("account__name"), "account__name");
        let (a, b) = ("x".repeat(70) + "a", "x".repeat(70) + "b");
        assert_eq!(short(&a).len(), MAX_NAME);
        assert_ne!(short(&a), short(&b));
    }

    #[test]
    fn a_table_is_not_taken_for_another() {
        let sql = "FROM m_sales.terms t_r JOIN m_sales.\"x\"";
        assert!(has_name(sql, "m_sales.terms"));
        assert!(!has_name(sql, "m_sales.term") && !has_name(sql, "sales.terms"));
    }
}
