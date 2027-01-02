//! Sends the data of the companies whose hour has come.

use std::time::Duration;

use crm_guards::{Catalogue, Conditions};
use crm_kernel::services::Caller;
use crm_kernel::snowflake::{self as links, Turn};
use crm_kernel::{Db, Error, Permission, Result};
use futures_util::StreamExt;
use uuid::Uuid;

use super::client::{Session, SnowflakeFailure};
use super::statements;
use crate::options::{Options, PAGE, Wishes};
use crate::reading::Reader;
use crate::refused::Refused;
use crate::serving::{LONGEST, tables};
use crate::tables::Table;

/// Between two looks at what is to be done.
const PAUSE: Duration = Duration::from_secs(60);
/// Companies whose data are sent at the same time.
const AT_ONCE: usize = 3;
/// Snowflake advises a megabyte at most for a statement with its data.
const MOST_BYTES: usize = 900 * 1024;

/// Goes on for as long as the program runs.
pub async fn keep_sending(db: Db, caller: Caller) {
    loop {
        if let Err(error) = send_all(&db, &caller).await {
            tracing::error!(
                ?error,
                "what is to be sent to Snowflake cannot be looked after"
            );
        }
        tokio::time::sleep(PAUSE).await;
    }
}

/// Sends what is to be sent by now.
pub async fn send_all(db: &Db, caller: &Caller) -> Result<()> {
    let due = futures_util::stream::iter(links::due(db).await?);
    due.for_each_concurrent(AT_ONCE, |tenant| send(db, caller, tenant))
        .await;
    Ok(())
}

/// Sends the data of a company, unless someone else is at it.
pub async fn send(db: &Db, caller: &Caller, tenant: Uuid) {
    let done = async {
        let Some(turn) = links::take_turn(db, tenant).await? else {
            return Ok(());
        };
        let (done, tables) = match send_tables(db, caller, &turn).await {
            Ok((tables, rows)) => {
                let count = i32::try_from(tables.len()).unwrap_or(i32::MAX);
                (Ok((count, rows)), Some(tables))
            }
            Err(Trouble::There(failure)) => {
                // Not its words: they may quote a value.
                let code = match &failure {
                    SnowflakeFailure::Refuses { code, .. } => code,
                    _ => "",
                };
                tracing::warn!(code, tenant_id = %tenant, "Snowflake did not take the data");
                (Err(failure), None)
            }
            Err(Trouble::Here(error)) => {
                tracing::error!(?error, tenant_id = %tenant, "data for Snowflake cannot be read");
                (Err(SnowflakeFailure::Unread), None)
            }
        };
        let done = done.map_err(|failure| serde_json::to_value(failure).unwrap_or_default());
        turn.end(db, done, tables.as_deref()).await
    };
    let done: Result<()> = done.await;
    if let Err(error) = done {
        tracing::error!(?error, tenant_id = %tenant, "data were not sent to Snowflake");
    }
}

enum Trouble {
    There(SnowflakeFailure),
    Here(Refused),
}

impl From<SnowflakeFailure> for Trouble {
    fn from(failure: SnowflakeFailure) -> Self {
        Self::There(failure)
    }
}

impl From<Refused> for Trouble {
    fn from(refused: Refused) -> Self {
        Self::Here(refused)
    }
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        Self::Here(error.into())
    }
}

/// Gives the names of the tables that are there now, and how many rows went.
async fn send_tables(
    db: &Db,
    caller: &Caller,
    turn: &Turn,
) -> std::result::Result<(Vec<String>, i64), Trouble> {
    let ctx = &turn.ctx;
    let session = Session::new(caller, &turn.login.place, &turn.login.private_key)?;
    let mut tx = db.begin(ctx, Permission::Member).await?;
    let catalogue = Catalogue::load(&mut tx).await?;
    let all = tables(&mut tx, &catalogue).await?;
    let guards: Vec<_> = all.iter().filter_map(|one| one.guard.clone()).collect();
    let reader = Reader {
        tables: &all,
        catalogue: &catalogue,
        conditions: Conditions::load(&mut tx, ctx, &catalogue, &guards, 1).await?,
        wishes: Wishes {
            page: PAGE,
            exact: true,
        },
    };
    drop(tx);
    let names: Vec<String> = all.iter().map(statements::name_of).collect();
    let gone = turn.tables.iter().filter(|name| !names.contains(name));
    let gone: Vec<&String> = gone.collect();
    let every: Vec<String> = names.iter().chain(gone.iter().copied()).cloned().collect();
    turn.will_have(db, &every).await?;
    let (places, all_names) = (&all, &names);
    let session = &session;
    // The reader goes in it: it is not for two at a time.
    let sent = async move {
        let mut rows = 0;
        for table in places {
            session.run(&statements::create(table), None).await?;
            let mut options = Options::default();
            loop {
                let query = reader.page(table, None, &options)?;
                // Page by page: nothing is held here while Snowflake works.
                let mut tx = db.begin(ctx, Permission::Member).await?;
                tx.limit_time(LONGEST).await?;
                let page = query.read(&mut tx).await?;
                drop(tx);
                rows += i64::try_from(page.rows.len()).unwrap_or(i64::MAX);
                send_page(session, table, &page.rows).await?;
                match page.next {
                    Some(after) => options.after = Some(after),
                    None => break,
                }
            }
        }
        // All at the end: they go together, one after the other.
        for name in all_names {
            session.run(&statements::prepare(name), None).await?;
            session.run(&statements::replace(name), None).await?;
        }
        Ok::<_, Trouble>(rows)
    };
    let sent = sent.await;
    // Even half-way: what is apart is for nobody.
    for name in &every {
        let dropped = session.run(&statements::drop_apart(name), None).await;
        // The trouble that is told is the first one.
        if sent.is_err() && dropped.is_err() {
            break;
        }
        dropped?;
    }
    let rows = sent?;
    for name in gone {
        session.run(&statements::drop(name), None).await?;
    }
    Ok((names, rows))
}

async fn send_page(
    session: &Session<'_>,
    table: &Table,
    rows: &[String],
) -> std::result::Result<(), SnowflakeFailure> {
    let insert = statements::insert(table);
    for rows in parts(rows, MOST_BYTES) {
        let rows = format!("[{}]", rows.join(","));
        session.run(&insert, Some(&rows)).await?;
    }
    Ok(())
}

/// Cuts a page in parts of this size at most. A row that is larger goes alone.
fn parts(rows: &[String], most: usize) -> Vec<&[String]> {
    let mut parts = Vec::new();
    let (mut start, mut size) = (0, 0);
    for (at, row) in rows.iter().enumerate() {
        if at > start && size + row.len() + 1 > most {
            parts.push(&rows[start..at]);
            (start, size) = (at, 0);
        }
        size += row.len() + 1;
    }
    if start < rows.len() {
        parts.push(&rows[start..]);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_goes_in_parts_and_no_row_is_lost() {
        let rows: Vec<String> = ["aa", "bb", "cccccccccc", "d"].map(str::to_owned).into();
        let cut = parts(&rows, 6);
        assert_eq!(cut, [&rows[..2], &rows[2..3], &rows[3..]]);
        assert!(parts(&[], 6).is_empty());
    }
}
