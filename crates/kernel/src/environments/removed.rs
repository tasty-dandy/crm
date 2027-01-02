//! Settings that a version takes away while records may still have them.

use serde::Serialize;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use ts_rs::TS;

use super::profiles;
use super::settings::{Settings, SettingsState, literal};
use super::wholes::Whole;
use crate::culture::Labels;
use crate::{Result, TenantTx};

/// Column that tells since when a row is put aside.
pub(super) const ARCHIVED: &str = "archived_at";

/// What becomes of the records if such a setting really goes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Held {
    /// The value they have there is erased.
    Value,
    /// What has it is deleted, and the rest of the record stays.
    Part,
    /// The records themselves, or the rows of a table linked to some.
    Records,
    /// People, who get the profile that every tenant has for its members.
    Profile,
}

/// A setting that goes away. It is a row of one of the tables of settings.
#[derive(Debug)]
pub struct Removal {
    /// The `id` of that row.
    pub(super) id: String,
    pub(super) held: Held,
    /// Queries that give, each one, how many records have it.
    pub(super) used: Vec<String>,
    /// What to put back to keep it. `None` if a new setting took its
    /// place.
    pub(super) keep: Option<Vec<Kept>>,
    /// What to do to the records before it goes.
    pub(super) erase: Vec<String>,
    /// All that goes with it, for a module or what it is made of.
    pub(super) whole: Option<Whole>,
    /// The tables that are erased with it.
    pub(super) tables: Vec<Emptied>,
    /// It was put aside already: someone wants it gone for good.
    pub(super) archived: bool,
    /// What the records have there is never erased: it can only be put aside.
    pub(super) never_erased: bool,
}

/// A table whose rows go away.
#[derive(Debug)]
pub struct Emptied {
    /// Its full name.
    pub table: String,
    /// Several of its rows, as people know them.
    pub labels: Labels,
    /// A single one, if that has a name.
    pub one: Option<Labels>,
    /// It was put aside before the rest, and does not come back with it.
    pub apart: bool,
}

/// A setting that the records do not allow yet: someone corrects them first.
#[derive(Debug)]
pub struct Correction {
    /// The `id` of its row, in one of the tables of settings.
    pub(super) id: String,
    /// Queries that give, each one, how many records are to be corrected.
    pub(super) counts: Vec<String>,
    /// Statements that only leave the first value to these records. Nobody is asked to correct
    /// them when a copy goes back to its version: they were only trying.
    pub(super) erase: Vec<String>,
}

impl Correction {
    /// Those that have several values, for something that is to have only one.
    pub fn several_values(id: impl ToString, counts: Vec<String>) -> Self {
        Self {
            id: id.to_string(),
            counts,
            erase: Vec::new(),
        }
    }

    /// Statements that only leave the first value.
    pub fn erase(mut self, statements: Vec<String>) -> Self {
        self.erase = statements;
        self
    }
}

/// A setting that records follow as it was when they started. A version leaves them there. They
/// stop when a copy gives up the changes that made it so.
#[derive(Debug)]
pub struct Tried {
    /// The `id` of its row, in one of the tables of settings.
    pub(super) id: String,
    /// The query that gives how many records follow it.
    pub(super) used: String,
    /// The statement that has them stop.
    pub(super) erase: String,
}

impl Tried {
    pub fn new(id: impl ToString, used: String, erase: String) -> Self {
        Self {
            id: id.to_string(),
            used,
            erase,
        }
    }
}

/// A row that stays among the settings.
#[derive(Clone, Debug)]
pub struct Kept {
    table: &'static str,
    row: Value,
    archived: bool,
}

impl Kept {
    /// `table` is the full name.
    pub fn as_it_was(table: &'static str, row: Value) -> Self {
        Self {
            table,
            row,
            archived: false,
        }
    }

    /// Nobody can choose it any more.
    pub fn archived(table: &'static str, row: Value) -> Self {
        Self {
            table,
            row,
            archived: true,
        }
    }
}

impl Removal {
    /// `None` if the row has no id. It can be kept with [`Removal::keeping`].
    pub fn new(row: &Value, held: Held) -> Option<Self> {
        Some(Self {
            id: row["id"].as_str()?.to_owned(),
            held,
            used: Vec::new(),
            keep: None,
            erase: Vec::new(),
            whole: None,
            tables: Vec::new(),
            archived: !row[ARCHIVED].is_null() && held == Held::Records,
            never_erased: false,
        })
    }

    /// `count` is a query that gives how many records have it.
    pub fn used(mut self, count: String) -> Self {
        self.used.push(count);
        self
    }

    /// A statement that takes it away from the records.
    pub fn erase(mut self, statement: String) -> Self {
        self.erase.push(statement);
        self
    }

    /// It goes with all that is in it, and these tables. It can be put aside
    /// unless it is already.
    pub fn whole(mut self, whole: Whole, tables: Vec<Emptied>) -> Self {
        for one in &tables {
            self.used
                .push(format!("SELECT count(*) FROM {}", one.table));
        }
        self.whole = Some(whole);
        self.tables = tables;
        self
    }

    /// As long as records have something there, it can only be put aside.
    pub fn never_erased(mut self, never: bool) -> Self {
        self.never_erased = never;
        self
    }

    pub fn keeping(mut self, rows: Vec<Kept>) -> Self {
        self.keep = Some(rows);
        self
    }
}

/// A text inside SQL.
pub fn quoted(text: &str) -> String {
    literal(text)
}

impl Settings {
    pub fn corrections(&self, before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
        let modules = self.modules().iter();
        modules
            .flat_map(|module| module.corrections(before, after))
            .collect()
    }

    /// What records follow of changes that are given up.
    pub fn followed(&self, before: &SettingsState, after: &SettingsState) -> Vec<Tried> {
        let modules = self.modules().iter();
        modules
            .flat_map(|module| module.followed(before, after))
            .collect()
    }

    pub fn removals(&self, before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
        let modules = self.modules().iter();
        let all = profiles::removals(before, after)
            .into_iter()
            .chain(modules.flat_map(|module| module.removals(before, after)));
        let mut all = together(all);
        for removal in &mut all {
            let Some(whole) = &removal.whole else {
                continue;
            };
            let modules = self.modules().iter();
            for (table, query) in modules.flat_map(|module| module.lost_with(before, whole)) {
                removal.tables.push(table);
                removal.used.push(query);
            }
        }
        all
    }
}

/// The records of several modules can have the same setting: someone chooses
/// once for all of them.
fn together(all: impl Iterator<Item = Removal>) -> Vec<Removal> {
    let mut removals: Vec<Removal> = Vec::new();
    for removal in all {
        let Some(same) = removals.iter_mut().find(|other| other.id == removal.id) else {
            removals.push(removal);
            continue;
        };
        // What is lost most.
        if removal.held == Held::Part {
            same.held = Held::Part;
        }
        same.used.extend(removal.used);
        same.erase.extend(removal.erase);
        same.keep = same.keep.take().zip(removal.keep).map(|(mut rows, more)| {
            rows.extend(more);
            rows
        });
    }
    removals
}

pub(super) fn rows<'a>(state: &'a SettingsState, table: &str) -> &'a [Value] {
    state.get(table).map_or(&[], Vec::as_slice)
}

pub(super) fn has(rows: &[Value], column: &str, row: &Value) -> bool {
    rows.iter().any(|other| other[column] == row[column])
}

/// How many records these queries find. Only the program writes them.
pub(super) async fn count(tx: &mut TenantTx, queries: &[String]) -> Result<i64> {
    let mut total = 0;
    for query in queries {
        let found: i64 = sqlx::query_scalar(AssertSqlSafe(query.clone()))
            .fetch_one(tx.conn())
            .await?;
        total += found;
    }
    Ok(total)
}

/// Puts back what is kept. `now` is when it is archived.
pub(super) fn put_back(state: &mut SettingsState, kept: Vec<Kept>, now: &str) {
    for Kept {
        table,
        mut row,
        archived,
    } in kept
    {
        let rows = state.entry(table.to_owned()).or_default();
        if has(rows, "id", &row) {
            continue;
        }
        if let Some(date) = row.get_mut(ARCHIVED)
            && date.is_null()
            && archived
        {
            *date = Value::from(now);
        }
        rows.push(row);
        rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_is_kept_is_archived_once() {
        let mut state = SettingsState::from([("t".to_owned(), vec![json!({ "id": "b" })])]);
        let row = json!({ "id": "a", "archived_at": null });
        put_back(
            &mut state,
            vec![Kept::archived("t", row.clone()), Kept::as_it_was("t", row)],
            "today",
        );
        assert_eq!(
            state["t"],
            [
                json!({ "id": "a", "archived_at": "today" }),
                json!({ "id": "b" })
            ]
        );
    }

    #[test]
    fn a_setting_of_several_modules_is_one_choice() {
        let row = json!({ "id": "a" });
        let removal = |held, name: &str| {
            Removal::new(&row, held)
                .unwrap()
                .used(name.to_owned())
                .erase(name.to_owned())
        };
        let kept = || vec![Kept::as_it_was("t", row.clone())];
        let all = [
            removal(Held::Value, "one").keeping(kept()),
            removal(Held::Part, "two").keeping(kept()),
        ];
        let [both] = &together(all.into_iter())[..] else {
            panic!("they are the same")
        };
        assert_eq!(both.held, Held::Part);
        assert_eq!(both.used, ["one", "two"]);
        assert_eq!(both.erase, ["one", "two"]);
        assert!(both.keep.is_some());
        let all = [
            removal(Held::Value, "one").keeping(kept()),
            removal(Held::Value, "two"),
        ];
        assert!(together(all.into_iter())[0].keep.is_none());
    }
}
