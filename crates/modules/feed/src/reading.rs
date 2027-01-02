//! Reads the rows. All the work is for the database: nothing is left out here afterwards.
//!
//! A page starts after the last row of the one before, never at a rank: a record added or
//! changed in the meantime moves nothing. Without any order asked for, that of the
//! identifiers, that never change.

use crm_guards::{Catalogue, Conditions};
use crm_kernel::{Error, TenantTx};
use futures_util::TryStreamExt;
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{AssertSqlSafe, Row};

use crate::filter::{Values, condition};
use crate::links::{Way, ways};
use crate::options::{After, Options, Wishes};
use crate::refused::{Result, invalid, no_column};
use crate::tables::{Column, Kind, Table, Type};

/// Rows linked to a single one that can be read with it.
pub const MOST_LINKED: usize = 1_000;
/// Raised by `feed.at_most`.
pub const TOO_MANY: &str = "CRM22";
/// How far to go down from a table, and how many ways in all.
const MOST_LEVELS: usize = 4;
const MOST_WAYS: usize = 12;
/// A page ends there, whatever the number of its rows: texts can be very long.
const MOST_BYTES: usize = 16 * 1024 * 1024;

/// A page of a table.
pub struct Page {
    /// Each one in JSON.
    pub rows: Vec<String>,
    pub count: Option<i64>,
    /// If there is more.
    pub next: Option<After>,
}

pub struct Reader<'a> {
    pub tables: &'a [Table],
    pub catalogue: &'a Catalogue,
    pub conditions: Conditions<'a>,
    pub wishes: Wishes,
}

/// The row that a program comes from, to read those linked to it: `account(…)/contact__emails`.
pub struct Origin<'a> {
    pub table: &'a Table,
    pub key: Vec<String>,
    pub way: Way<'a>,
}

/// What is being written for one query.
struct Writing {
    /// The first one is for the guards: see [`Conditions`].
    values: Values,
    /// How many tables it reads so far, for each to have names of its own.
    tables: usize,
}

impl Writing {
    fn new() -> Self {
        Self {
            values: Values(vec![String::new()]),
            tables: 0,
        }
    }

    fn prefix(&mut self) -> String {
        self.tables += 1;
        format!("t{}_", self.tables)
    }
}

/// An order, whose last columns are the key.
struct Order<'a> {
    columns: Vec<(&'a Column, bool)>,
    /// How many of them were asked for.
    asked: usize,
}

impl<'a> Order<'a> {
    fn of(table: &'a Table, asked: &[(String, bool)]) -> Result<Self> {
        let mut columns: Vec<(&Column, bool)> = Vec::new();
        for (name, down) in asked {
            let column = table.column(name);
            let column = column.ok_or_else(|| no_column(&table.name, name))?;
            if !columns.iter().any(|(one, _)| one.name == column.name) {
                columns.push((column, *down));
            }
        }
        let asked = columns.len();
        for key in table.key() {
            if !columns.iter().any(|(one, _)| one.name == key.name) {
                columns.push((key, false));
            }
        }
        Ok(Self { columns, asked })
    }

    /// What has no value comes before everything, as the standard has it.
    fn sql(&self, prefix: &str) -> String {
        let all = self.columns.iter().enumerate().map(|(at, (column, down))| {
            let sql = column.sql.replace('#', prefix);
            match (down, at < self.asked) {
                (true, _) => format!("{sql} DESC NULLS LAST"),
                (false, true) => format!("{sql} ASC NULLS FIRST"),
                // Never empty: in this form, the index of the key gives them.
                (false, false) => sql,
            }
        });
        all.collect::<Vec<_>>().join(", ")
    }

    /// The condition for what comes after a row.
    fn after(&self, prefix: &str, after: &After, values: &mut Values) -> Result<String> {
        if after.values.len() != self.columns.len() {
            return Err(invalid("$skiptoken goes with another $orderby."));
        }
        let columns = self.columns.iter().zip(&after.values);
        let columns: Vec<_> = columns
            .map(|((column, down), value)| {
                let value = value.as_ref().map(|value| values.add(value, column.kind));
                (column.sql.replace('#', prefix), *down, value)
            })
            .collect();
        if self.asked == 0 {
            let names: Vec<_> = columns.iter().map(|(sql, ..)| sql.as_str()).collect();
            let given: Option<Vec<_>> = columns.iter().map(|(.., one)| one.clone()).collect();
            let given = given.ok_or_else(|| invalid("$skiptoken is not complete."))?;
            return Ok(format!("({}) > ({})", names.join(", "), given.join(", ")));
        }
        let mut ways = Vec::new();
        for (at, (sql, down, value)) in columns.iter().enumerate() {
            let further = match (down, value) {
                (false, Some(value)) => format!("{sql} > {value}"),
                (false, None) => format!("{sql} IS NOT NULL"),
                (true, Some(value)) => format!("({sql} < {value} OR {sql} IS NULL)"),
                (true, None) => continue,
            };
            let same = columns[..at].iter().map(|(sql, _, value)| match value {
                Some(value) => format!("{sql} = {value}"),
                None => format!("{sql} IS NULL"),
            });
            let all: Vec<_> = same.chain([further]).collect();
            ways.push(format!("({})", all.join(" AND ")));
        }
        match ways.is_empty() {
            true => Ok("false".to_owned()),
            false => Ok(format!("({})", ways.join(" OR "))),
        }
    }
}

impl Reader<'_> {
    /// Only the rows that the owner of the key sees, and those of a prepared view.
    pub fn conditions(&self, table: &Table, prefix: &str) -> Result<Vec<String>> {
        let mut all: Vec<_> = self.catalogue.allowed(table.read).into_iter().collect();
        if let Some(record) = table.record {
            let row = table.record_row.replace('#', prefix);
            all.extend(self.catalogue.seen(record, &row));
        }
        if let (Kind::View, Some(object)) = (table.kind, &table.object) {
            let row = table.record_row.replace('#', prefix);
            all.push(format!("{row}.\"archived_at\" IS NULL"));
            if let Some(guard) = &table.guard {
                let met = self.conditions.sql(guard, object, &row);
                all.push(format!("({})", met.map_err(Error::conflict)?));
            }
        }
        Ok(all)
    }

    fn filtered(
        &self,
        table: &Table,
        options: &Options,
        prefix: &str,
        writing: &mut Writing,
    ) -> Result<Vec<String>> {
        let mut all = self.conditions(table, prefix)?;
        if let Some(filter) = &options.filter {
            all.push(condition(table, prefix, filter, &mut writing.values)?);
        }
        Ok(all)
    }

    /// Only the row with this key, if it can be read.
    fn keyed(
        &self,
        table: &Table,
        key: &[String],
        prefix: &str,
        writing: &mut Writing,
    ) -> Result<Vec<String>> {
        let mut all = self.conditions(table, prefix)?;
        for (column, value) in table.key().iter().zip(key) {
            let sql = column.sql.replace('#', prefix);
            let value = writing.values.add(value, column.kind);
            all.push(format!("{sql} = {value}"));
        }
        Ok(all)
    }

    /// Only the rows linked to that one. None are for one that cannot be read.
    fn linked(&self, origin: &Origin, prefix: &str, writing: &mut Writing) -> Result<String> {
        let from = writing.prefix();
        let mut conditions = self.keyed(origin.table, &origin.key, &from, writing)?;
        conditions.push(format!(
            "{} = {}",
            origin.way.there.sql.replace('#', prefix),
            origin.way.here.sql.replace('#', &from)
        ));
        Ok(format!(
            "EXISTS (SELECT 1 FROM {} {})",
            origin.table.from.replace('#', &from),
            only(&conditions)
        ))
    }

    /// What follows SELECT for the JSON of a row.
    fn shown(
        &self,
        table: &Table,
        options: &Options,
        prefix: &str,
        level: usize,
        writing: &mut Writing,
    ) -> Result<String> {
        let mut shown = Vec::new();
        let all = match &options.select {
            None => table.columns.iter().collect(),
            Some(names) if names.iter().any(|name| name == "*") => table.columns.iter().collect(),
            Some(names) => {
                let mut columns: Vec<&Column> = Vec::new();
                for name in names {
                    // That of a linked row goes with $expand.
                    if options.expand.iter().any(|(way, _)| way == name) {
                        continue;
                    }
                    let column = table.column(name);
                    let column = column.ok_or_else(|| no_column(&table.name, name))?;
                    if !columns.iter().any(|one| one.name == column.name) {
                        columns.push(column);
                    }
                }
                columns
            }
        };
        for column in all {
            let sql = column.sql.replace('#', prefix);
            let sql = match column.kind {
                Type::Number if self.wishes.exact => format!("({sql})::text"),
                _ => sql,
            };
            shown.push(format!("{sql} AS \"{}\"", column.name));
        }
        if !options.expand.is_empty() && level >= MOST_LEVELS {
            return Err(invalid(format!(
                "$expand goes down {MOST_LEVELS} levels at most: read the tables one by one."
            )));
        }
        let ways = ways(self.tables, table);
        for (name, options) in &options.expand {
            let way = ways.iter().find(|way| way.name == *name);
            let way = way.ok_or_else(|| no_column(&table.name, name))?;
            if writing.tables > MOST_WAYS {
                return Err(invalid(format!(
                    "$expand follows {MOST_WAYS} links at most: read the tables one by one."
                )));
            }
            let inner = writing.prefix();
            let columns = self.shown(way.to, options, &inner, level + 1, writing)?;
            let mut conditions = self.filtered(way.to, options, &inner, writing)?;
            conditions.push(format!(
                "{} = {}",
                way.there.sql.replace('#', &inner),
                way.here.sql.replace('#', prefix)
            ));
            let query = format!(
                "SELECT row_to_json({inner}x) AS j
                 FROM {} CROSS JOIN LATERAL (SELECT {columns}) {inner}x WHERE {}",
                way.to.from.replace('#', &inner),
                conditions.join(" AND ")
            );
            shown.push(match way.many {
                false => format!("({query} LIMIT 1) AS \"{name}\""),
                true => format!(
                    "(SELECT feed.at_most({MOST_LINKED}, count(*), COALESCE(json_agg(j), '[]'))
                      FROM ({query} ORDER BY {} LIMIT {}) {inner}y) AS \"{name}\"",
                    Order::of(way.to, &[])?.sql(&inner),
                    MOST_LINKED + 1
                ),
            });
        }
        Ok(shown.join(", "))
    }

    /// How many rows there are, whatever the pages.
    pub fn count(
        &self,
        table: &Table,
        origin: Option<&Origin>,
        options: &Options,
    ) -> Result<Query> {
        let mut writing = Writing::new();
        let prefix = writing.prefix();
        let mut conditions = self.filtered(table, options, &prefix, &mut writing)?;
        if let Some(origin) = origin {
            conditions.push(self.linked(origin, &prefix, &mut writing)?);
        }
        let sql = format!(
            "SELECT count(*) FROM {} {}",
            table.from.replace('#', &prefix),
            only(&conditions)
        );
        Ok(self.query(sql, writing))
    }

    fn query(&self, sql: String, writing: Writing) -> Query {
        let mut values = writing.values.0;
        values.remove(0);
        Query {
            sql,
            guards: self.conditions.input(),
            values,
        }
    }

    pub fn page(
        &self,
        table: &Table,
        origin: Option<&Origin>,
        options: &Options,
    ) -> Result<PageQuery> {
        let count = options.count.then(|| self.count(table, origin, options));
        let size = options
            .top
            .map_or(self.wishes.page, |top| top.min(self.wishes.page));
        let mut writing = Writing::new();
        let prefix = writing.prefix();
        let order = Order::of(table, &options.order)?;
        let shown = self.shown(table, options, &prefix, 0, &mut writing)?;
        let mut conditions = self.filtered(table, options, &prefix, &mut writing)?;
        if let Some(origin) = origin {
            conditions.push(self.linked(origin, &prefix, &mut writing)?);
        }
        if let Some(after) = &options.after {
            conditions.push(order.after(&prefix, after, &mut writing.values)?);
        }
        let place = order.columns.iter().map(|(column, _)| {
            let sql = column.sql.replace('#', &prefix);
            format!("({sql})::text")
        });
        let place = place.collect::<Vec<_>>().join(", ");
        // One more, to know whether it is the last page.
        let sql = format!(
            "SELECT (SELECT row_to_json(x)::text FROM (SELECT {shown}) x), ARRAY[{place}]
             FROM {} {} ORDER BY {} LIMIT {} OFFSET {}",
            table.from.replace('#', &prefix),
            only(&conditions),
            order.sql(&prefix),
            size + 1,
            options.skip
        );
        Ok(PageQuery {
            count: count.transpose()?,
            rows: self.query(sql, writing),
            size,
            top: options.top,
        })
    }

    /// The row with this key.
    pub fn one(&self, table: &Table, key: &[String], options: &Options) -> Result<Query> {
        let mut writing = Writing::new();
        let prefix = writing.prefix();
        let shown = self.shown(table, options, &prefix, 0, &mut writing)?;
        let conditions = self.keyed(table, key, &prefix, &mut writing)?;
        Ok(self.single(table, &prefix, &shown, &conditions, writing))
    }

    /// The only one that a row is linked to this way.
    pub fn one_linked(&self, origin: &Origin, options: &Options) -> Result<Query> {
        let table = origin.way.to;
        let mut writing = Writing::new();
        let prefix = writing.prefix();
        let shown = self.shown(table, options, &prefix, 0, &mut writing)?;
        let mut conditions = self.conditions(table, &prefix)?;
        conditions.push(self.linked(origin, &prefix, &mut writing)?);
        Ok(self.single(table, &prefix, &shown, &conditions, writing))
    }

    fn single(
        &self,
        table: &Table,
        prefix: &str,
        shown: &str,
        conditions: &[String],
        writing: Writing,
    ) -> Query {
        let sql = format!(
            "SELECT (SELECT row_to_json(x)::text FROM (SELECT {shown}) x) FROM {} {} LIMIT 1",
            table.from.replace('#', prefix),
            only(conditions)
        );
        self.query(sql, writing)
    }
}

/// One that is ready to be sent, with its values.
pub struct Query {
    sql: String,
    /// See [`Conditions`].
    guards: Json<Value>,
    values: Vec<String>,
}

impl Query {
    fn ready(self) -> sqlx::query::Query<'static, sqlx::Postgres, sqlx::postgres::PgArguments> {
        let values = self.values.into_iter();
        let query = sqlx::query(AssertSqlSafe(self.sql)).bind(self.guards);
        values.fold(query, |query, value| query.bind(value))
    }

    pub async fn count(self, tx: &mut TenantTx) -> Result<i64> {
        Ok(self.ready().fetch_one(tx.conn()).await?.try_get(0)?)
    }

    pub async fn row(self, tx: &mut TenantTx) -> Result<Option<String>> {
        let row = self.ready().fetch_optional(tx.conn()).await?;
        Ok(row.map(|row| row.try_get(0)).transpose()?)
    }
}

pub struct PageQuery {
    count: Option<Query>,
    rows: Query,
    size: usize,
    top: Option<usize>,
}

impl PageQuery {
    pub async fn read(self, tx: &mut TenantTx) -> Result<Page> {
        let Self { size, top, .. } = self;
        let mut page = Page {
            rows: Vec::new(),
            count: None,
            next: None,
        };
        if let Some(count) = self.count {
            page.count = Some(count.count(tx).await?);
        }
        if size == 0 {
            return Ok(page);
        }
        let mut rows = self.rows.ready().fetch(tx.conn());
        let (mut last, mut bytes) = (Vec::new(), 0);
        while let Some(row) = rows.try_next().await? {
            if page.rows.len() == size || bytes > MOST_BYTES {
                page.next = Some(After { values: last });
                break;
            }
            let text: String = row.try_get(0)?;
            last = row.try_get(1)?;
            bytes += text.len();
            page.rows.push(text);
        }
        // The program only wanted so many.
        if top.is_some_and(|top| page.rows.len() >= top) {
            page.next = None;
        }
        Ok(page)
    }
}

fn only(conditions: &[String]) -> String {
    match conditions.is_empty() {
        true => String::new(),
        false => format!("WHERE {}", conditions.join(" AND ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::sample;

    fn after(order: &[(&str, bool)], values: &[Option<&str>]) -> String {
        let table = sample();
        let order: Vec<_> = order
            .iter()
            .map(|(name, down)| ((*name).to_owned(), *down))
            .collect();
        let after = After {
            values: values.iter().map(|one| one.map(str::to_owned)).collect(),
        };
        let order = Order::of(&table, &order).unwrap();
        order.after("t_", &after, &mut Values::default()).unwrap()
    }

    #[test]
    fn without_an_order_the_index_of_the_key_gives_the_pages() {
        let id = Some("0190e5a0-0000-7000-8000-000000000000");
        assert_eq!(after(&[], &[id]), "(t_r.\"id\") > ($1::text::uuid)");
        let order = Order::of(&sample(), &[]).unwrap().sql("t_");
        assert_eq!(order, "t_r.\"id\"");
    }

    #[test]
    fn what_has_no_value_is_not_lost_between_two_pages() {
        let up = after(&[("name", false)], &[None, Some("x")]);
        assert_eq!(
            up,
            "((t_r.\"name\" IS NOT NULL) OR (t_r.\"name\" IS NULL AND t_r.\"id\" > $1::text::uuid))"
        );
        let down = after(&[("name", true)], &[Some("a"), Some("x")]);
        assert!(down.contains("(t_r.\"name\" < $1::text::text OR t_r.\"name\" IS NULL)"));
        let end = after(&[("name", true)], &[None, Some("x")]);
        assert_eq!(
            end,
            "((t_r.\"name\" IS NULL AND t_r.\"id\" > $1::text::uuid))"
        );
    }
}
