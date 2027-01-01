//! Settings that change in the production without any version: see
//! [`SettingsTable::live`](super::SettingsTable::live). A version made elsewhere knows
//! nothing of it, and takes nothing of it away.

use std::collections::BTreeMap;

use serde_json::Value;

use super::removed::{has, rows};
use super::settings::{Settings, SettingsState};
use crate::{Result, TenantTx};

impl Settings {
    /// What a production really goes from and to with a version, from what the versions
    /// say: with what it changed by itself.
    pub async fn with_live(
        &self,
        tx: &mut TenantTx,
        before: &mut SettingsState,
        after: &mut SettingsState,
    ) -> Result<()> {
        let live: Vec<_> = self.tables().filter(|table| table.live).collect();
        if live.is_empty() {
            return Ok(());
        }
        let mut now = self.read(tx).await?;
        let asked = after.clone();
        for table in &live {
            let now = now.remove(table.name()).unwrap_or_default();
            let was = before.insert(table.name().to_owned(), now.clone());
            let wanted = after.entry(table.name().to_owned()).or_default();
            *wanted = merged(
                &was.unwrap_or_default(),
                std::mem::take(wanted),
                &now,
                table.unique,
            );
        }
        // What the production added may be in something that the version takes away. Nothing
        // else goes: the version may bring something else under the same name.
        let wholes = self.removals(before, after).into_iter();
        for whole in wholes.filter_map(|one| one.whole) {
            let left = self.without(after, &whole);
            for name in live.iter().map(|table| table.name()) {
                let (left, asked) = (rows(&left, name), rows(&asked, name));
                if let Some(all) = after.get_mut(name) {
                    all.retain(|row| has(left, "id", row) || has(asked, "id", row));
                }
            }
        }
        Ok(())
    }

    /// Whether these are the same, but for what a production changes by itself.
    pub fn same_but_live(&self, one: &SettingsState, other: &SettingsState) -> bool {
        let mut tables = self.tables().filter(|table| !table.live);
        tables.all(|table| rows(one, table.name()) == rows(other, table.name()))
    }

    /// What a version adds in the place of what the production added by itself under the
    /// same name: the ids of both, the new one first.
    pub fn replaced(
        &self,
        before: &SettingsState,
        after: &SettingsState,
    ) -> BTreeMap<String, String> {
        let mut all = BTreeMap::new();
        for table in self.tables().filter(|table| table.live) {
            let (was, now) = (rows(before, table.name()), rows(after, table.name()));
            all.extend(replaced(was, now, table.unique));
        }
        all
    }
}

/// See [`Settings::replaced`]: among the rows of one table.
pub fn replaced(was: &[Value], now: &[Value], unique: &[&str]) -> Vec<(String, String)> {
    let text = |row: &Value| row["id"].as_str().unwrap_or_default().to_owned();
    let added = now.iter().filter(|row| !has(was, "id", row));
    let pairs = added.filter_map(|row| {
        let mut gone = was.iter().filter(|old| !has(now, "id", old));
        let old = gone.find(|old| same_name(old, row, unique))?;
        Some((text(row), text(old)))
    });
    pairs.collect()
}

fn same_name(one: &Value, other: &Value, unique: &[&str]) -> bool {
    !unique.is_empty() && unique.iter().all(|column| one[column] == other[column])
}

type ById<'a> = BTreeMap<&'a str, &'a Value>;

fn by_id(rows: &[Value]) -> ById<'_> {
    let rows = rows.iter();
    rows.filter_map(|row| Some((row["id"].as_str()?, row)))
        .collect()
}

/// The rows of a table once the version is there. `was` and `wanted`: in the version of the
/// production and in the new one. `now`: what the production has.
///
/// What only the production changed stays. What the version changes wins. What it adds takes
/// the place of what the production added under the same name.
fn merged(was: &[Value], wanted: Vec<Value>, now: &[Value], unique: &[&str]) -> Vec<Value> {
    let (known, there) = (by_id(was), by_id(now));
    let mut all = Vec::new();
    for row in &wanted {
        let id = row["id"].as_str().unwrap_or_default();
        match known.get(id) {
            // The version says nothing of it: as it is, even if it is gone.
            Some(same) if *same == row => all.extend(there.get(id).map(|row| (*row).clone())),
            _ => all.push(row.clone()),
        }
    }
    for row in now {
        let id = row["id"].as_str().unwrap_or_default();
        let added = !known.contains_key(id);
        if added
            && !all
                .iter()
                .any(|other| other["id"] == row["id"] || same_name(other, row, unique))
        {
            all.push(row.clone());
        }
    }
    all.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    all
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(id: &str, key: &str, name: &str) -> Value {
        json!({ "id": id, "key": key, "name": name })
    }

    fn of(was: &[Value], wanted: &[Value], now: &[Value]) -> Vec<Value> {
        merged(was, wanted.to_vec(), now, &["key"])
    }

    #[test]
    fn what_the_production_did_by_itself_stays() {
        let known = [row("1", "a", "A"), row("2", "b", "B")];
        // Renamed, deleted and added, with a version that says nothing of them.
        let now = [row("1", "a", "A2"), row("3", "c", "C")];
        assert_eq!(of(&known, &known, &now), now);
    }

    #[test]
    fn what_a_version_changes_wins() {
        let known = [row("1", "a", "A"), row("2", "b", "B")];
        let wanted = [row("1", "a", "new"), row("4", "d", "D")];
        let now = [row("1", "a", "A2"), known[1].clone(), row("3", "c", "C")];
        let after = [wanted[0].clone(), now[2].clone(), wanted[1].clone()];
        assert_eq!(of(&known, &wanted, &now), after);
    }

    #[test]
    fn the_same_name_is_not_there_twice() {
        let (theirs, ours) = (row("9", "c", "C"), row("3", "c", "here"));
        assert!(of(&[], std::slice::from_ref(&theirs), &[ours]) == [theirs]);
    }
}
