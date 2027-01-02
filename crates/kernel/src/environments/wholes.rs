//! What a tenant made as one, and that goes away as one: a module, or one of its
//! objects or tables. All the settings that only mean something with it go too,
//! those of the roles included. It can also be put aside: its settings and its
//! records stay as they are, and nobody sees them any more.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use super::changes::{self, Change};
use super::profiles::{PROFILES, ROLES};
use super::removed::{ARCHIVED, has, rows};
use super::settings::{Settings, SettingsState};
use crate::culture::Labels;
use crate::own::PREFIX;
use crate::{Result, TenantTx, auth, events};

/// Columns of what can be put aside, next to `archived_at`: who did it, and what
/// it held then.
const BY: &str = "archived_by";
const HELD: &str = "held";

/// A module of the tenant, or some of its tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    /// Key of the module.
    module: String,
    /// Full names of the tables. The module with all that is in it otherwise.
    tables: Option<BTreeSet<String>>,
}

/// How many records or rows a table has, or had when it was put aside.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HeldRows {
    /// Full name of the table.
    pub table: String,
    /// Several of them, as people know them.
    pub labels: Labels,
    /// A single one, if that has a name.
    pub one: Option<Labels>,
    #[ts(type = "number")]
    pub count: i64,
}

impl Whole {
    pub fn module(key: &str) -> Self {
        Self {
            module: key.to_owned(),
            tables: None,
        }
    }

    /// Tables of a module, by their full names.
    pub fn tables(module: &str, tables: impl IntoIterator<Item = String>) -> Self {
        Self {
            module: module.to_owned(),
            tables: Some(tables.into_iter().collect()),
        }
    }

    /// Whether it is the whole module with this key.
    pub fn is_module(&self, key: &str) -> bool {
        self.tables.is_none() && self.module == key
    }

    /// Whether this is in it: a type of record, a table, or a screen.
    pub fn has(&self, name: &str) -> bool {
        match &self.tables {
            None => name
                .strip_prefix(PREFIX)
                .and_then(|own| own.split_once(['.', ':']))
                .is_some_and(|(module, _)| module == self.module),
            // A type of record is named after its table.
            Some(tables) => tables.contains(&name.replacen(':', ".", 1)),
        }
    }

    /// Whether a permission is about something in it.
    fn grants(&self, permission: &str) -> bool {
        let about = permission.rsplit_once('.').map(|(about, _)| about);
        about.is_some_and(|about| self.has(about))
    }
}

/// Takes the permissions that `is_gone` tells away from the roles.
pub fn revoke_permissions(state: &mut SettingsState, is_gone: impl Fn(&str) -> bool) {
    for role in state.get_mut(ROLES).into_iter().flatten() {
        if let Some(permissions) = role["permissions"].as_array_mut() {
            permissions.retain(|name| !name.as_str().is_some_and(&is_gone));
        }
        if let Some(scopes) = role["scopes"].as_object_mut() {
            scopes.retain(|name, _| !is_gone(name));
        }
    }
}

/// Gives them back to the roles that had them and are still there.
pub fn grant_permissions_again(
    state: &mut SettingsState,
    before: &SettingsState,
    was_gone: impl Fn(&str) -> bool,
) {
    for role in state.get_mut(ROLES).into_iter().flatten() {
        let Some(was) = rows(before, ROLES)
            .iter()
            .find(|was| was["id"] == role["id"])
        else {
            continue;
        };
        // It may have become one that is the same everywhere.
        if role["is_admin"] == true || role["is_default"] == true {
            continue;
        }
        let theirs = was["permissions"].as_array().into_iter().flatten();
        let theirs = theirs.filter(|name| name.as_str().is_some_and(&was_gone));
        if let Some(permissions) = role["permissions"].as_array_mut() {
            for name in theirs {
                if !permissions.contains(name) {
                    permissions.push(name.clone());
                }
            }
            permissions.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        }
        let theirs = was["scopes"].as_object().into_iter().flatten();
        if let Some(scopes) = role["scopes"].as_object_mut() {
            for (name, scope) in theirs.filter(|(name, _)| was_gone(name)) {
                scopes.entry(name).or_insert_with(|| scope.clone());
            }
        }
    }
}

/// How something is put aside.
pub(super) struct Mark<'a> {
    /// The `id` of its row.
    pub id: &'a str,
    pub at: &'a str,
    pub by: &'a str,
    pub held: &'a [HeldRows],
}

impl Settings {
    /// These settings without what goes away.
    pub fn without(&self, state: &SettingsState, whole: &Whole) -> SettingsState {
        let mut left = state.clone();
        for module in self.modules() {
            module.take_away(&mut left, whole);
        }
        revoke_permissions(&mut left, |name| whole.grants(name));
        left
    }

    /// Whether what goes away can still come back: nothing took its names.
    pub(super) fn can_return(
        &self,
        before: &SettingsState,
        after: &SettingsState,
        whole: &Whole,
    ) -> bool {
        let without = self.without(before, whole);
        self.tables().all(|table| {
            let (left, now) = (rows(&without, table.name()), rows(after, table.name()));
            let gone = rows(before, table.name()).iter();
            let mut gone = gone.filter(|row| !has(left, "id", row));
            let columns = table.unique;
            columns.is_empty()
                || gone.all(|row| {
                    let mut others = now.iter().filter(|other| other["id"] != row["id"]);
                    !others.any(|other| columns.iter().all(|column| other[column] == row[column]))
                })
        })
    }

    /// Puts back all that went away with it, as it was, but put aside.
    pub(super) fn put_aside(
        &self,
        state: &mut SettingsState,
        before: &SettingsState,
        whole: &Whole,
        mark: &Mark<'_>,
    ) {
        let without = self.without(before, whole);
        let profiles = rows(state, PROFILES).to_vec();
        for table in self.tables() {
            let name = table.name();
            let gone = rows(before, name).iter();
            let gone = gone.filter(|row| !has(rows(&without, name), "id", row));
            let gone: Vec<Value> = gone.cloned().collect();
            let now = state.entry(name.to_owned()).or_default();
            for mut row in gone {
                let of = &row["profile_id"];
                let left = of.is_null() || profiles.iter().any(|profile| profile["id"] == *of);
                if !left || has(now, "id", &row) {
                    continue;
                }
                if row["id"] == mark.id
                    && let Some(row) = row.as_object_mut()
                {
                    row.insert(ARCHIVED.to_owned(), mark.at.into());
                    row.insert(BY.to_owned(), mark.by.into());
                    row.insert(HELD.to_owned(), json!(mark.held));
                }
                now.push(row);
            }
            now.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        }
        grant_permissions_again(state, before, |name| whole.grants(name));
        for module in self.modules() {
            module.put_aside(state, before, whole);
        }
    }
}

/// What the row of something put aside held then. Nothing for the others.
pub(super) fn held(row: &Value) -> Vec<HeldRows> {
    if row[ARCHIVED].is_null() {
        return Vec::new();
    }
    Vec::<HeldRows>::deserialize(&row[HELD]).unwrap_or_default()
}

/// What comes back with this change of settings, by the `id` of each thing that
/// was put aside.
pub(super) fn back(
    before: &SettingsState,
    after: &SettingsState,
) -> HashMap<String, Vec<HeldRows>> {
    let mut back = HashMap::new();
    for (table, was) in before {
        for row in was {
            let held = held(row);
            let now = rows(after, table).iter();
            let mut now = now.filter(|now| now["id"] == row["id"]);
            if let Some(id) = row["id"].as_str()
                && now.any(|now| now[ARCHIVED].is_null())
                && !held.is_empty()
            {
                back.insert(id.to_owned(), held);
            }
        }
    }
    back
}

/// The settings of a tenant, with all that its transaction already changed.
pub async fn settings_now(tx: &mut TenantTx) -> Result<SettingsState> {
    tx.settings().read(tx).await
}

/// These settings without something, as the modules see it.
pub fn settings_without(tx: &TenantTx, state: &SettingsState, whole: &Whole) -> SettingsState {
    tx.settings().without(state, whole)
}

/// To call once something is no longer archived, in the settings of the tenant.
pub async fn come_back(tx: &mut TenantTx) -> Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        module.come_back(tx).await?;
    }
    Ok(())
}

/// Key of the module of the tenant that has a setting, if one has.
pub fn module_with(tx: &TenantTx, state: &SettingsState, id: &str) -> Option<String> {
    let settings = tx.settings();
    let mut modules = settings.tables().filter_map(|table| table.module);
    modules.find_map(|module| module(state).remove(id))
}

/// Refuses settings that cannot be used as they are.
pub fn check_settings(tx: &TenantTx, state: &SettingsState) -> Result<()> {
    tx.settings().check(state)
}

/// Refuses to go from some settings to others while records need what goes away.
pub async fn check_held(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    let settings = tx.settings();
    for module in settings.modules() {
        module.check_held(tx, before, after).await?;
    }
    Ok(())
}

/// What differs between two settings, in the words of those who change them.
pub fn describe_settings(
    tx: &TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<Vec<Change>> {
    changes::describe(&tx.settings(), before, after)
}

/// Changes the settings from some to others, with the tables of the records, as a
/// version does. Someone is changing the settings, and records the event.
pub async fn change_settings(
    tx: &mut TenantTx,
    before: &SettingsState,
    after: &SettingsState,
) -> Result<()> {
    let mut steps = vec![
        "SET CONSTRAINTS ALL DEFERRED;".to_owned(),
        // Rather fail than keep everyone waiting.
        "SET LOCAL lock_timeout = '3s';".to_owned(),
        // The records are locked meanwhile, for people.
        "SELECT set_config('app.settings_version', 'whole', true);".to_owned(),
    ];
    steps.extend(tx.settings().steps(Some(before), after, &[]));
    steps.push("SELECT set_config('app.settings_version', '', true);".to_owned());
    // What is in the settings is quoted, and the names were checked: see `steps`.
    sqlx::raw_sql(AssertSqlSafe(steps.join("\n")))
        .execute(tx.conn())
        .await?;
    let changed = rows(before, ROLES).iter().filter(|was| {
        let mut now = rows(after, ROLES).iter();
        now.any(|now| now["id"] == was["id"] && now != *was)
    });
    let changed: Vec<Uuid> = changed
        .filter_map(|role| role["id"].as_str()?.parse().ok())
        .collect();
    events::record_all(tx, auth::ROLE_UPDATED, &changed).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_knows_what_is_in_it() {
        let module = Whole::module("sales");
        for name in ["m_sales:deal", "m_sales.deal__lines", "m_sales:page:home"] {
            assert!(module.has(name), "{name}");
        }
        assert!(!module.has("m_sales2:deal"));
        assert!(!module.has("account"));
        assert!(module.grants("m_sales:page:home.read"));

        let deal = Whole::tables(
            "sales",
            ["m_sales.deal", "m_sales.deal__lines"].map(str::to_owned),
        );
        assert!(deal.has("m_sales:deal") && deal.has("m_sales.deal__lines"));
        assert!(!deal.has("m_sales:deal2") && !deal.has("m_sales:page:deal"));
        assert!(deal.grants("m_sales:deal.write") && !deal.grants("m_sales:page:deal.read"));
    }

    #[test]
    fn roles_get_their_rights_back() {
        let role = |id: &str, permissions: Value, scopes: Value| json!({ "id": id, "permissions": permissions, "scopes": scopes });
        let before = SettingsState::from([(
            ROLES.to_owned(),
            vec![
                role(
                    "a",
                    json!(["accounts.read", "m_sales:deal.read"]),
                    json!({ "m_sales:deal.read": "team" }),
                ),
                role("gone", json!(["m_sales:deal.read"]), json!({})),
            ],
        )]);
        let whole = Whole::module("sales");
        let mut after = before.clone();
        revoke_permissions(&mut after, |name| whole.grants(name));
        assert_eq!(
            after[ROLES][0],
            role("a", json!(["accounts.read"]), json!({}))
        );
        after.get_mut(ROLES).unwrap().pop();
        grant_permissions_again(&mut after, &before, |name| whole.grants(name));
        assert_eq!(after[ROLES], before[ROLES][..1]);
    }
}
