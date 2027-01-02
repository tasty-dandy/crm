//! The views that an administrator prepares for the reports: a type of record, a guard, and
//! some columns, its own or those of a record that it has a single one of. Each one is one
//! more table for the programs, even if its type of record is not exposed.

use std::collections::BTreeSet;

use crm_guards::{Catalogue, GUARD, Guard};
use crm_kernel::culture::{self, Labels};
use crm_kernel::events;
use crm_kernel::measures::{self, OF_STEP, OF_WORKFLOW};
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Error, Reason as Common, Result, SettingsState, TenantTx};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::objects::{VIEW_CREATED, VIEW_DELETED, VIEW_UPDATED};
use crate::tables::{self, BETWEEN, Column, Kind, PEOPLE, Table, Type, joined, name_of, within};
use crate::{Reason, VIEW, VIEWS};

const COLUMNS: &str = "id, key, labels, object, guard, columns";
/// Not those of what is archived: nobody looks at its records.
const SHOWN: &str = "NOT schemas.is_archived(object)";
/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";
/// A view only has the records that are not archived: this would say nothing.
const ARCHIVED: &str = "archived_at";

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export, rename = "ReportView")]
pub struct View {
    pub id: Uuid,
    /// Its name for the programs. Never changes, nor does the type of record.
    pub key: String,
    #[sqlx(json)]
    pub labels: Labels,
    pub object: String,
    pub guard: Option<String>,
    pub columns: Vec<String>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReportViewInput")]
pub struct Input {
    pub key: String,
    pub object: String,
    pub labels: Labels,
    pub guard: Option<String>,
    pub columns: Vec<String>,
}

/// What may change once it is published.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ReportViewUpdate")]
pub struct Update {
    pub labels: Labels,
    pub guard: Option<String>,
    pub columns: Vec<String>,
}

/// A column that a view can have.
pub struct Offered<'a> {
    /// Its name in the view.
    pub name: String,
    /// Where it is, and what leads there from the record. None for its own.
    pub through: Option<(&'a Column, &'a Table)>,
    pub column: &'a Column,
}

impl Offered<'_> {
    pub fn labels(&self) -> Labels {
        match self.through {
            Some((link, _)) => within(&link.labels, &self.column.labels),
            None => self.column.labels.clone(),
        }
    }
}

/// The table of a type of record that a view can be about.
pub fn main_of<'a>(tables: &'a [Table], object: &str) -> Option<&'a Table> {
    let mut tables = tables.iter();
    let of = |table: &&Table| table.object.as_deref() == Some(object);
    tables.find(|table| table.kind == Kind::Record && object != PEOPLE && of(table))
}

/// The columns that a view can have, besides the identifier that it always has.
pub fn offered<'a>(tables: &'a [Table], main: &'a Table) -> Vec<Offered<'a>> {
    let own = main.columns[main.keys..].iter();
    let own = own.filter(|column| column.name != ARCHIVED || !column.added.is_empty());
    let mut offered: Vec<_> = own
        .map(|column| Offered {
            name: column.name.clone(),
            through: None,
            column,
        })
        .collect();
    let mut taken: BTreeSet<String> = offered.iter().map(|one| one.name.clone()).collect();
    for link in &main.columns {
        let to = link.link.as_ref().filter(|to| to.column == "id");
        let to = to.and_then(|to| tables.iter().find(|table| table.name == to.table));
        let Some(to) = to.filter(|table| table.kind == Kind::Record) else {
            continue;
        };
        // What a linked record is, not where it leads nor when it changed.
        let inner = to.columns[to.keys..].iter().filter(|column| {
            let dated = column.kind == Type::Moment && column.supplied.is_none();
            column.kind != Type::Id && !(dated && column.added.is_empty())
        });
        for column in inner {
            let name = joined(&[&link.name, &column.name]);
            if taken.insert(name.clone()) {
                offered.push(Offered {
                    name,
                    through: Some((link, to)),
                    column,
                });
            }
        }
    }
    offered
}

/// Why it cannot be used: its guard is not there, or depends on who looks.
fn guard_problem(guards: &[Guard], object: &str, key: &str) -> Option<Error> {
    let mut guards = guards.iter();
    match guards.find(|guard| guard.key == key && guard.object == object) {
        None => Some(Error::invalid(crm_guards::Reason::UnknownGuard)),
        Some(guard) if guard.other.is_some() => {
            Some(Error::invalid(crm_guards::Reason::UnknownGuard))
        }
        Some(guard) if guard.depends_on_who_looks() => {
            Some(Error::invalid(Reason::ViewGuardAboutMe))
        }
        Some(_) => None,
    }
}

/// Whether all that it relies on is there.
pub fn is_sound(view: &View, tables: &[Table], guards: &[Guard]) -> bool {
    let Some(main) = main_of(tables, &view.object) else {
        return false;
    };
    let offered = offered(tables, main);
    let guard = view.guard.as_deref();
    guard.is_none_or(|key| guard_problem(guards, &view.object, key).is_none())
        && (view.columns.iter()).all(|name| offered.iter().any(|one| one.name == *name))
}

/// The table that it is for the programs. None for who may not see its records, or if its
/// guard cannot be used: rather nothing than too much.
pub fn table(
    view: &View,
    tables: &[Table],
    guards: &[Guard],
    catalogue: &Catalogue,
    ctx: &Context,
) -> Option<Table> {
    let main = main_of(tables, &view.object).filter(|main| ctx.allows(main.read))?;
    if let Some(key) = &view.guard
        && guard_problem(guards, &view.object, key).is_some()
    {
        return None;
    }
    let mut columns = main.key().to_vec();
    for one in offered(tables, main) {
        if !view.columns.contains(&one.name) {
            continue;
        }
        let mut column = one.column.clone();
        if let Some((link, to)) = one.through {
            if !ctx.allows(to.read) {
                continue;
            }
            column.sql = through(link, to, one.column, catalogue);
            column.link = None;
        }
        column.labels = one.labels();
        column.name = one.name;
        columns.push(column);
    }
    Some(Table {
        name: view.key.clone(),
        labels: view.labels.clone(),
        kind: Kind::View,
        columns,
        guard: view.guard.clone(),
        ..main.clone()
    })
}

/// What the linked record has there, if the reader sees it.
fn through(link: &Column, to: &Table, column: &Column, catalogue: &Catalogue) -> String {
    const ROW: &str = "#l_";
    let inner = |sql: &str| sql.replace('#', ROW);
    let key = inner(&to.columns[0].sql);
    let seen = to.record.and_then(|record| {
        let row = inner(to.record_row);
        catalogue.seen(record, &row)
    });
    let conditions = catalogue.allowed(to.read).into_iter().chain(seen);
    let conditions: String = conditions.map(|one| format!(" AND {one}")).collect();
    format!(
        "(SELECT {} FROM {} WHERE {key} = {}{conditions})",
        inner(&column.sql),
        inner(&to.from),
        link.sql
    )
}

/// Those that the key of this request reads.
pub async fn tables(
    tx: &mut TenantTx,
    tables: &[Table],
    catalogue: &Catalogue,
) -> Result<Vec<Table>> {
    let views = all(tx).await?;
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let guards = crm_guards::all(tx).await?;
    let ctx = tx.context();
    let made = views.iter();
    let made = made.filter_map(|view| table(view, tables, &guards, catalogue, ctx));
    // A type of record that came since with this name keeps it.
    Ok(made
        .filter(|view| !tables.iter().any(|table| table.name == view.name))
        .collect())
}

pub async fn all(tx: &mut TenantTx) -> Result<Vec<View>> {
    let sql = format!("SELECT {COLUMNS} FROM feed.views WHERE {SHOWN} ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

async fn get(tx: &mut TenantTx, id: Uuid) -> Result<View> {
    let sql = format!("SELECT {COLUMNS} FROM feed.views WHERE id = $1 AND {SHOWN}");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

pub async fn create(tx: &mut TenantTx, input: Input) -> Result<View> {
    let Input {
        key,
        object,
        labels,
        guard,
        columns,
    } = input;
    // What it relies on is not deleted meanwhile, nor its name given.
    uses::lock(tx).await?;
    let tables = tables::all(tx).await?;
    if key.is_empty() {
        return Err(Error::invalid(Common::Required).on("key"));
    }
    // The names made of several ones are those of the tables of the company.
    let letter = key.starts_with(|first: char| first.is_ascii_lowercase());
    if !letter || !crm_schemas::is_key(&key) || key.contains(BETWEEN) {
        return Err(Error::invalid(Reason::ViewKeyFormat).on("key"));
    }
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT FROM feed.views WHERE key = $1)")
        .bind(&key)
        .fetch_one(tx.conn())
        .await?;
    if taken || tables.iter().any(|table| table.name == key) {
        return Err(Error::conflict(Reason::ViewKeyTaken { key }).on("key"));
    }
    let rest = Update {
        labels,
        guard,
        columns,
    };
    let view = wanted(tx, &tables, Uuid::now_v7(), key, object, rest).await?;
    let sql = format!("INSERT INTO feed.views ({COLUMNS}) VALUES ($1, $2, $3, $4, $5, $6)");
    sqlx::query(AssertSqlSafe(sql))
        .bind(view.id)
        .bind(&view.key)
        .bind(Json(&view.labels))
        .bind(&view.object)
        .bind(&view.guard)
        .bind(&view.columns)
        .execute(tx.conn())
        .await?;
    events::record(tx, VIEW_CREATED, view.id).await?;
    Ok(view)
}

/// Does nothing if it is already so.
pub async fn update(tx: &mut TenantTx, id: Uuid, input: Update) -> Result<View> {
    uses::lock(tx).await?;
    let before = get(tx, id).await?;
    let tables = tables::all(tx).await?;
    let view = wanted(tx, &tables, id, before.key, before.object, input).await?;
    sqlx::query("UPDATE feed.views SET labels = $2, guard = $3, columns = $4 WHERE id = $1")
        .bind(id)
        .bind(Json(&view.labels))
        .bind(&view.guard)
        .bind(&view.columns)
        .execute(tx.conn())
        .await?;
    events::record(tx, VIEW_UPDATED, id).await?;
    Ok(view)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    get(tx, id).await?;
    sqlx::query("DELETE FROM feed.views WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, VIEW_DELETED, id).await
}

async fn wanted(
    tx: &mut TenantTx,
    tables: &[Table],
    id: Uuid,
    key: String,
    object: String,
    input: Update,
) -> Result<View> {
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    check_labels(tx, &labels, id).await?;
    let (guard, columns) = checked(tx, tables, &object, input.guard, &input.columns).await?;
    Ok(View {
        id,
        key,
        labels,
        object,
        guard,
        columns,
    })
}

/// What someone chose, before it is saved or tried. The columns in the order of the record.
pub async fn checked(
    tx: &mut TenantTx,
    tables: &[Table],
    object: &str,
    guard: Option<String>,
    columns: &[String],
) -> Result<(Option<String>, Vec<String>)> {
    let main = main_of(tables, object);
    let main = main.ok_or_else(|| Error::invalid(Reason::UnknownExposedObject).on("object"))?;
    let guard = guard.filter(|key| !key.is_empty());
    if let Some(key) = &guard
        && let Some(problem) = guard_problem(&crm_guards::all(tx).await?, object, key)
    {
        return Err(problem.on("guard"));
    }
    let offered = offered(tables, main);
    let known = |name: &&String| offered.iter().any(|one| one.name == **name);
    if let Some(name) = columns.iter().find(|name| !known(name)) {
        let name = name.clone();
        return Err(Error::invalid(Reason::UnknownExposedColumn { name }).on("columns"));
    }
    let chosen = offered.into_iter().map(|one| one.name);
    let chosen: Vec<_> = chosen.filter(|name| columns.contains(name)).collect();
    if chosen.is_empty() {
        return Err(Error::invalid(Common::Required).on("columns"));
    }
    Ok((guard, chosen))
}

/// Two views never have the same name.
async fn check_labels(tx: &mut TenantTx, labels: &Labels, except: Uuid) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM feed.views, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE id <> $2
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::ReportViewExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

fn usage(view: View) -> Usage {
    Usage {
        object: VIEW,
        id: view.id,
        labels: view.labels,
    }
}

/// Whether a column is this property of the company, in the table of its records.
fn is_field(table: &Table, column: &Column, key: &str) -> bool {
    table.kind == Kind::Record
        && !column.added.is_empty()
        && (column.name == key || column.name == joined(&["extended", key]))
}

/// The views that rely on a guard, a property, a workflow or one of its steps.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, GUARD | PROPERTY | OF_WORKFLOW | OF_STEP) {
        return Ok(Vec::new());
    }
    let mut views = all(tx).await?;
    if matches!(setting.kind, OF_WORKFLOW | OF_STEP) && !views.is_empty() {
        let tables = tables::all(tx).await?;
        views.retain(|view| {
            let Some(main) = main_of(&tables, &view.object) else {
                return false;
            };
            let offered = offered(&tables, main);
            let mut chosen = offered
                .iter()
                .filter(|one| view.columns.contains(&one.name));
            chosen.any(|one| {
                let key = one.column.measured.as_ref();
                key.is_some_and(|key| measures::relies_on(key, None, setting))
            })
        });
        return Ok(views.into_iter().map(usage).collect());
    }
    if setting.kind == GUARD {
        views.retain(|view| view.guard.as_deref() == Some(setting.key));
        return Ok(views.into_iter().map(usage).collect());
    }
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let records = tx.records().await?;
    let within = records.iter().find(|one| {
        let properties = one.object.properties;
        properties.is_some_and(|one| one.target == setting.within)
    });
    let Some(within) = within.map(|record| name_of(record.object.name)) else {
        return Ok(Vec::new());
    };
    let tables = tables::all(tx).await?;
    views.retain(|view| {
        let Some(main) = main_of(&tables, &view.object) else {
            return false;
        };
        let is =
            |table: &Table, column| table.name == within && is_field(table, column, setting.key);
        let offered = offered(&tables, main);
        let mut chosen = offered
            .iter()
            .filter(|one| view.columns.contains(&one.name));
        chosen.any(|one| match one.through {
            // What leads to the other record, or what is read there.
            Some((link, to)) => is(main, link) || is(to, one.column),
            None => is(main, one.column),
        })
    });
    Ok(views.into_iter().map(usage).collect())
}

/// Those that lost something.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let mut views = all(tx).await?;
    if views.is_empty() {
        return Ok(Vec::new());
    }
    let tables = tables::all(tx).await?;
    let guards = crm_guards::all(tx).await?;
    views.retain(|view| !is_sound(view, &tables, &guards));
    Ok(views.into_iter().map(usage).collect())
}

/// Refuses settings where a view lacks its guard.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let guards = settings.get("guards.guards").into_iter().flatten();
    let guards: BTreeSet<_> = guards.filter_map(|row| row["key"].as_str()).collect();
    for row in settings.get(VIEWS).into_iter().flatten() {
        let view = View::deserialize(row)?;
        if view
            .guard
            .is_some_and(|guard| !guards.contains(guard.as_str()))
        {
            let name = view.labels;
            return Err(Error::conflict(Reason::ViewGuardMissing { name }));
        }
    }
    Ok(())
}

/// Whether a view lets out who the records of a type are.
pub fn tells_who(view: &View, tables: &[Table], object: &str) -> bool {
    let Some(main) = main_of(tables, &view.object) else {
        return false;
    };
    let offered = offered(tables, main);
    let mut chosen = offered
        .iter()
        .filter(|one| view.columns.contains(&one.name));
    chosen.any(|one| {
        let table = one.through.map_or(main, |(_, to)| to);
        one.column.personal && table.object.as_deref() == Some(object)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tables::sample;

    #[test]
    fn a_view_has_the_columns_of_a_single_linked_record() {
        let tables = [sample()];
        let names: Vec<_> = offered(&tables, &tables[0])
            .into_iter()
            .map(|one| one.name)
            .collect();
        let all = [
            "name",
            "size",
            "updated_at",
            "group_id",
            "group_id__name",
            "group_id__size",
        ];
        assert_eq!(names, all);
    }

    #[test]
    fn a_version_has_the_guard_of_its_views() {
        let view = |guard| {
            json!({ "id": Uuid::nil(), "key": "customers", "labels": { "fr": "Clients" },
                    "object": "account", "guard": guard, "columns": ["name"] })
        };
        let state = |view, guards| {
            SettingsState::from([
                (VIEWS.to_owned(), vec![view]),
                ("guards.guards".to_owned(), guards),
            ])
        };
        let guard = json!({ "key": "is_customer" });
        assert!(check_settings(&state(view(Some("is_customer")), vec![guard])).is_ok());
        assert!(check_settings(&state(view(None), Vec::new())).is_ok());
        assert!(check_settings(&state(view(Some("is_customer")), Vec::new())).is_err());
    }
}
