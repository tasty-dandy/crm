//! What the settings of a tenant are, and how to go from some to others.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::code::Code;
use super::profiles::{self, PROFILES, ROLES, TEAMS};
use crate::events::ObjectType;
use crate::structure::{Block, Structure};
use crate::{Module, Permission, Result, TenantTx, auth, migrate, timezone};

/// Among all the settings, the ids of the rows of a table that belong to a module
/// of the tenant, each with the key of this one.
pub type InModules = fn(&SettingsState) -> HashMap<String, String>;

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
    /// Tells the module that its rows belong to, if tenants make modules with it.
    pub(super) module: Option<InModules>,
    /// Every row belongs to one.
    pub(super) only_modules: bool,
    /// Where the files that a row holds are.
    pub(super) files: Option<RowFiles>,
    /// Two rows never have the same values in all of these columns.
    pub(super) unique: &'static [&'static str],
    /// They change in the production too.
    pub(super) live: bool,
}

/// A column that holds files: the content of each one, by name.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowFiles {
    pub column: &'static str,
    /// In the folder of the module, holds one for each row, named after its `key`.
    pub folder: &'static str,
}

impl SettingsTable {
    /// `name` is the full one. Every row is a setting, and has an `id`.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            only: None,
            rows: None,
            lists: false,
            module: None,
            only_modules: false,
            files: None,
            unique: &[],
            live: false,
        }
    }

    /// Every row belongs to a module of the tenant, that `module` tells. All that
    /// makes a module is in a folder of its own in the git repository: it
    /// could be taken elsewhere one day.
    pub const fn in_modules(self, module: InModules) -> Self {
        Self {
            only_modules: true,
            ..self.also_in_modules(module)
        }
    }

    /// The same for some rows only: `module` leaves out the others.
    pub const fn also_in_modules(mut self, module: InModules) -> Self {
        self.module = Some(module);
        self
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
            module: None,
            only_modules: false,
            files: None,
            unique: &[],
            live: false,
        }
    }

    /// In the git repository, what is in this column is in files of their own: in
    /// `folder`, then in that of the row, named after its `key`. For a table whose
    /// rows are all in modules, with names of files that end neither in `.json` nor
    /// lead elsewhere.
    pub const fn with_files(mut self, column: &'static str, folder: &'static str) -> Self {
        self.files = Some(RowFiles { column, folder });
        self
    }

    /// They change in the production too, at once and without any version: nothing in the
    /// database depends on them. What is added there stays when a version comes that does
    /// not know it. A migration calls `kernel.guard_live_settings` for such a table, and
    /// [`SettingsLock::live`](super::SettingsLock::live) tells whether they can change now.
    pub const fn live(mut self) -> Self {
        self.live = true;
        self
    }

    /// What names a row: something that comes back finds these taken, or not.
    pub const fn named_by(mut self, columns: &'static [&'static str]) -> Self {
        self.unique = columns;
        self
    }

    pub(crate) fn name(&self) -> &'static str {
        self.name
    }

    fn condition(&self) -> String {
        self.rows
            .map_or(String::new(), |rows| format!(" WHERE {rows}"))
    }
}

const COMPANY: &str = "kernel.settings";

/// Every tenant had this one before it could choose, as those that are made.
const FIRST_TIMEZONE: &str = "Europe/Paris";

const KERNEL: [SettingsTable; 4] = [
    SettingsTable {
        name: COMPANY,
        only: Some(&["culture", "cultures", "currencies", "currency", "timezone"]),
        rows: None,
        lists: false,
        module: None,
        only_modules: false,
        files: None,
        unique: &[],
        live: false,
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

    /// The modules of the program, as people know them.
    pub fn blocks(&self) -> Vec<Block> {
        let mut blocks: Vec<Block> = Vec::new();
        for Structure { block, .. } in self.0.iter().filter_map(|module| module.structure()) {
            if !blocks.iter().any(|known| known.key == block.key) {
                blocks.push(block);
            }
        }
        blocks
    }

    /// Those that let someone start and end changing the settings of a copy,
    /// besides administrators.
    pub fn batches(&self) -> impl Iterator<Item = Permission> {
        let given = self.0.iter().flat_map(|module| module.batches());
        given.copied()
    }

    /// The code that the tenant wrote in them.
    pub fn code(&self, state: &SettingsState) -> Result<Vec<Code>> {
        let mut code = Vec::new();
        for module in self.0.iter() {
            code.extend(module.code(state)?);
        }
        Ok(code)
    }

    /// What received messages with some settings, and does not with others.
    pub fn receivers_gone(&self, before: &SettingsState, after: &SettingsState) -> Vec<Uuid> {
        let of = |state| -> Vec<Uuid> {
            let modules = self.modules().iter();
            modules.flat_map(|one| one.receivers(state)).collect()
        };
        let left = of(after);
        let mut gone = of(before);
        gone.retain(|id| !left.contains(id));
        gone
    }

    /// Refuses settings that cannot be used as they are.
    pub fn check(&self, state: &SettingsState) -> Result<()> {
        for row in rows(state, COMPANY) {
            timezone::named(row["timezone"].as_str().unwrap_or_default())?;
        }
        let blocks = self.blocks();
        let mut modules = self.0.iter();
        modules.try_for_each(|module| module.check_settings(state, &blocks))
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
        let company = state.get_mut(COMPANY).into_iter().flatten();
        for row in company.filter_map(Value::as_object_mut) {
            row.entry("timezone")
                .or_insert_with(|| json!(FIRST_TIMEZONE));
            // Nobody had chosen any.
            for key in ["currencies", "currency"] {
                row.entry(key).or_insert(Value::Null);
            }
        }
        for module in self.0.iter() {
            module.upgrade_settings(&mut state);
        }
        for table in self.tables() {
            state.entry(table.name.to_owned()).or_default();
        }
        state
    }

    /// What the modules give to every tenant since a version was made. `made`: what
    /// [`Self::requirements`] was then.
    pub fn complete(&self, state: &mut SettingsState, made: &Value) {
        for module in self.0.iter() {
            let from = made["modules"][module.name()].as_i64().unwrap_or_default();
            module.complete_settings(state, from);
        }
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
        let mut state: Value = sqlx::query_scalar(AssertSqlSafe(query))
            .fetch_one(tx.conn())
            .await?;
        // The migrations are read by people: their columns are always in the same order.
        state.sort_all_objects();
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
        let mut steps = vec![format!("SELECT kernel.start_version('v{version}');")];
        steps.extend(self.steps(before, after, erase));
        steps.push(format!("SELECT kernel.finish_version('v{version}');"));
        steps.join("\n\n") + "\n"
    }

    /// The SQL that gives up changes. `first` is what has the records fit in what was there
    /// before these changes, while everything is still as they made it.
    pub(super) fn way_back(
        &self,
        version: i32,
        now: &SettingsState,
        before: &SettingsState,
        first: &[String],
        erase: &[String],
    ) -> String {
        let mut steps = vec![format!("SELECT kernel.start_version('v{version}');")];
        steps.extend(first.iter().cloned());
        steps.extend(self.steps(Some(now), before, erase));
        steps.push(format!("SELECT kernel.finish_version('v{version}');"));
        steps.join("\n\n") + "\n"
    }

    /// The same, without what makes it a version.
    pub(super) fn steps(
        &self,
        before: Option<&SettingsState>,
        after: &SettingsState,
        erase: &[String],
    ) -> Vec<String> {
        let nothing = SettingsState::new();
        let mut steps = Vec::new();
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
        steps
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
