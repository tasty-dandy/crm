//! What the settings of a tenant are, and how to go from some to others.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use sqlx::AssertSqlSafe;

use super::profiles::{self, PROFILES, ROLES, TEAMS};
use crate::events::ObjectType;
use crate::{Module, Result, TenantTx, auth, migrate};

/// A table of settings, in the database of each tenant.
#[derive(Clone, Copy, Debug)]
pub struct SettingsTable {
    name: &'static str,
    /// For a table that always has one row: its columns that are settings.
    only: Option<&'static [&'static str]>,
    /// The rows that are settings, as a condition. All of them otherwise.
    rows: Option<&'static str>,
    /// For the values of lists: no module may have added any.
    pub(super) lists: bool,
}

impl SettingsTable {
    /// `name` is the full one. Every row is a setting, and has an `id`.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            only: None,
            rows: None,
            lists: false,
        }
    }

    /// Leaves out the rows that the program itself put there: the condition,
    /// in SQL, says which ones are settings.
    pub const fn only_rows(mut self, condition: &'static str) -> Self {
        self.rows = Some(condition);
        self
    }

    /// The same, for the values of the lists that the modules add. Each list is
    /// told by the [`ObjectType`] that has its key.
    pub const fn of_lists(name: &'static str) -> Self {
        Self {
            name,
            only: None,
            rows: None,
            lists: true,
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    fn condition(&self) -> String {
        self.rows
            .map_or(String::new(), |rows| format!(" WHERE {rows}"))
    }
}

const KERNEL: [SettingsTable; 4] = [
    SettingsTable {
        name: "kernel.settings",
        only: Some(&["culture", "cultures"]),
        rows: None,
        lists: false,
    },
    SettingsTable::new(ROLES),
    SettingsTable::new(TEAMS),
    SettingsTable::new(PROFILES),
];

/// The rows of each table of settings, as the database gives them, in the order
/// of their ids.
pub type SettingsState = BTreeMap<String, Vec<Value>>;

/// The settings of the installed modules.
#[derive(Clone)]
pub(crate) struct Settings(Arc<[Arc<dyn Module>]>);

impl Settings {
    pub fn new(modules: Vec<Arc<dyn Module>>) -> Self {
        Self(modules.into())
    }

    pub fn modules(&self) -> &[Arc<dyn Module>] {
        &self.0
    }

    /// Each table comes after those it refers to.
    pub fn tables(&self) -> impl DoubleEndedIterator<Item = &SettingsTable> {
        KERNEL
            .iter()
            .chain(self.0.iter().flat_map(|module| module.settings()))
    }

    /// What events are about in the kernel and in these modules: it tells what
    /// the rows of each table are.
    pub fn objects(&self) -> impl Iterator<Item = &'static ObjectType> {
        auth::OBJECTS
            .iter()
            .chain(self.0.iter().flat_map(|module| module.objects()))
    }

    /// The form of the tables that a version was made with: it can only be
    /// applied where it is the same, or more recent.
    pub fn requirements(&self) -> Value {
        let last = |module: &Arc<dyn Module>| {
            let last = module.migrations().last();
            let version = last.map_or(0, |migration| migration.version);
            (module.name(), version)
        };
        let modules: BTreeMap<_, _> = self.0.iter().map(last).collect();
        json!({ "format": 1, "kernel": migrate::tenant_version(), "modules": modules })
    }

    /// Settings kept by a former version of the program, as this one has them.
    pub fn upgraded(&self, mut state: SettingsState) -> SettingsState {
        profiles::upgrade(&mut state);
        for module in self.0.iter() {
            module.upgrade_settings(&mut state);
        }
        for table in self.tables() {
            state.entry(table.name.to_owned()).or_default();
        }
        state
    }

    /// All of them in one query, so as they were at the same moment.
    pub async fn read(&self, tx: &mut TenantTx) -> Result<SettingsState> {
        let tables: Vec<String> = self
            .tables()
            .map(|table| {
                let (name, condition) = (table.name, table.condition());
                let rows = match table.only {
                    None => format!(
                        "SELECT jsonb_agg(to_jsonb(t) ORDER BY t.id) FROM {name} t{condition}"
                    ),
                    Some(columns) => {
                        let columns: Vec<_> =
                            columns.iter().map(|c| format!("'{c}', t.{c}")).collect();
                        let columns = columns.join(", ");
                        format!("SELECT jsonb_agg(jsonb_build_object({columns})) FROM {name} t")
                    }
                };
                format!("'{name}', COALESCE(({rows}), '[]')")
            })
            .collect();
        // Names are those of the program.
        let query = format!("SELECT jsonb_build_object({})", tables.join(", "));
        let state: Value = sqlx::query_scalar(AssertSqlSafe(query))
            .fetch_one(tx.conn())
            .await?;
        Ok(serde_json::from_value(state)?)
    }

    /// The SQL that leads from some settings to others. Without any before, from
    /// those that every tenant starts with, whatever they are. `erase` is what
    /// becomes of the records, before the settings that they have go away.
    pub fn migration(
        &self,
        version: i32,
        before: Option<&SettingsState>,
        after: &SettingsState,
        erase: &[String],
    ) -> String {
        let nothing = SettingsState::new();
        let mut steps = vec![format!("SELECT kernel.start_version('v{version}');")];
        for module in self.0.iter() {
            steps.extend(module.restructure(before.unwrap_or(&nothing), after));
        }
        steps.extend(erase.iter().cloned());
        // First, since names can be given again.
        for table in self.tables().rev().filter(|table| table.only.is_none()) {
            let name = table.name;
            match before {
                None => steps.push(format!("DELETE FROM {name}{};", table.condition())),
                Some(before) => {
                    let gone = removed(rows(before, name), rows(after, name));
                    if !gone.is_empty() {
                        steps.push(format!(
                            "DELETE FROM {name} WHERE id IN ({});",
                            gone.join(", ")
                        ));
                    }
                }
            }
        }
        for table in self.tables() {
            let (old, new) = (
                rows(before.unwrap_or(&nothing), table.name),
                rows(after, table.name),
            );
            let step = match table.only {
                Some(_) if old == new => None,
                Some(_) => update(table.name, new, ""),
                None => {
                    let (known, added): (Vec<_>, Vec<_>) = new
                        .iter()
                        .cloned()
                        .partition(|row| find(old, row).is_some());
                    let changed: Vec<_> = known
                        .into_iter()
                        .filter(|row| find(old, row) != Some(row))
                        .collect();
                    let changed = update(table.name, &changed, " WHERE t.id = s.id");
                    steps.extend(changed);
                    insert(table.name, &added)
                }
            };
            steps.extend(step);
        }
        steps.push(format!("SELECT kernel.finish_version('v{version}');"));
        steps.join("\n\n") + "\n"
    }
}

fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
    state.get(table).map_or(&[], Vec::as_slice)
}

fn find<'a>(rows: &'a [Value], row: &Value) -> Option<&'a Value> {
    rows.iter().find(|other| other["id"] == row["id"])
}

fn removed(before: &[Value], after: &[Value]) -> Vec<String> {
    let gone = before.iter().filter(|row| find(after, row).is_none());
    gone.filter_map(|row| Some(literal(row["id"].as_str()?)))
        .collect()
}

/// Several rows in one statement: some refer to others of the same table.
fn insert(table: &str, rows: &[Value]) -> Option<String> {
    let columns = columns(rows)?.join(", ");
    Some(format!(
        "INSERT INTO {table} ({columns})\nSELECT {columns}\n{};",
        source(table, rows)
    ))
}

fn update(table: &str, rows: &[Value], condition: &str) -> Option<String> {
    let columns = columns(rows)?.into_iter().filter(|column| column != "id");
    let columns: Vec<_> = columns.map(|c| format!("{c} = s.{c}")).collect();
    let columns = columns.join(", ");
    Some(format!(
        "UPDATE {table} t SET {columns}\n{} s{condition};",
        source(table, rows)
    ))
}

/// Named one by one: a table can have more later, with values of their own.
fn columns(rows: &[Value]) -> Option<Vec<String>> {
    Some(rows.first()?.as_object()?.keys().cloned().collect())
}

fn source(table: &str, rows: &[Value]) -> String {
    let rows: Vec<_> = rows.iter().map(|row| format!("  {row}")).collect();
    let rows = literal(&format!("[\n{}\n]", rows.join(",\n")));
    format!("FROM jsonb_populate_recordset(NULL::{table}, {rows})")
}

/// A text inside SQL, whatever the settings of the server.
pub(super) fn literal(text: &str) -> String {
    let text = text.replace('\'', "''");
    if text.contains('\\') {
        format!(" E'{}'", text.replace('\\', "\\\\"))
    } else {
        format!("'{text}'")
    }
}
