//! The profiles among the settings: people have them, so none goes away without
//! something for them, and the tenant keeps an administrator.

use serde_json::{Value, json};
use uuid::Uuid;

use super::removed::{Held, Kept, Removal, has, rows};
use super::settings::{SettingsState, literal};
use crate::{Error, Reason, Result, TenantTx, auth};

pub(super) const ROLES: &str = "kernel.roles";
pub(super) const TEAMS: &str = "kernel.teams";
pub(super) const PROFILES: &str = "kernel.profiles";

/// People had a role of their own before the profiles. Each role became one,
/// with the same id: see the migration `0009_profiles.sql`. The first profiles
/// had no team, and the first roles let see all the records.
pub(super) fn upgrade(state: &mut SettingsState) {
    let roles = state.get_mut(ROLES).into_iter().flatten();
    for role in roles.filter_map(Value::as_object_mut) {
        role.entry("scopes").or_insert_with(|| json!({}));
    }
    if let Some(profiles) = state.get_mut(PROFILES) {
        for profile in profiles.iter_mut().filter_map(Value::as_object_mut) {
            profile.entry("team_id").or_insert(Value::Null);
        }
        return;
    }
    let profiles = rows(state, ROLES).iter().map(|role| {
        let builtin = if role["is_admin"] == true {
            Some("admin")
        } else if role["is_default"] == true {
            Some("default")
        } else {
            None
        };
        json!({
            "id": role["id"],
            "name": role["name"],
            "role_id": role["id"],
            "team_id": null,
            "builtin": builtin,
        })
    });
    let profiles = profiles.collect();
    state.insert(PROFILES.to_owned(), profiles);
}

/// Those that go away.
pub(super) fn removals(before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let new = rows(after, PROFILES);
    let gone = rows(before, PROFILES)
        .iter()
        .filter(|profile| !has(new, "id", profile));
    gone.filter_map(|profile| {
        let removal = Removal::new(profile, Held::Profile)?;
        let id = literal(&removal.id);
        let removal = removal
            .used(format!(
                "SELECT count(*) FROM kernel.members WHERE profile_id = {id}"
            ))
            .erase(format!(
                "UPDATE kernel.members
                 SET profile_id = (SELECT id FROM kernel.profiles WHERE builtin = 'default')
                 WHERE profile_id = {id};"
            ));
        Some(match kept(profile, before, after) {
            Some(rows) => removal.keeping(rows),
            None => removal,
        })
    })
    .collect()
}

/// What to put back to keep a profile: its role and its team too, if they go
/// away with it. `None` if its name or that of its role is taken. Without its
/// team, it can still be kept.
fn kept(profile: &Value, before: &SettingsState, after: &SettingsState) -> Option<Vec<Kept>> {
    if has(rows(after, PROFILES), "name", profile) {
        return None;
    }
    let mut kept = Vec::new();
    let of_profile = |role: &&Value| role["id"] == profile["role_id"];
    let roles = rows(after, ROLES);
    if !roles.iter().any(|role| of_profile(&role)) {
        let role = rows(before, ROLES).iter().find(of_profile)?;
        if has(roles, "name", role) {
            return None;
        }
        kept.push(Kept::as_it_was(ROLES, role.clone()));
    }
    let mut profile = profile.clone();
    let of_profile = |team: &&Value| team["id"] == profile["team_id"];
    let teams = rows(after, TEAMS);
    if !teams.iter().any(|team| of_profile(&team)) {
        match rows(before, TEAMS).iter().find(of_profile) {
            Some(team) if !has(teams, "name", team) => {
                kept.push(Kept::as_it_was(TEAMS, team.clone()));
            }
            _ => profile["team_id"] = Value::Null,
        }
    }
    kept.push(Kept::as_it_was(PROFILES, profile));
    Some(kept)
}

/// The profile that every tenant has for its members.
pub(super) fn default(state: &SettingsState) -> Option<Uuid> {
    let mut profiles = rows(state, PROFILES).iter();
    let default = profiles.find(|profile| profile["builtin"] == "default")?;
    default["id"].as_str()?.parse().ok()
}

/// Refuses settings with which nobody could administer the tenant any more:
/// what the profiles give may have changed.
pub(super) async fn check_admin(company: &mut TenantTx, after: &SettingsState) -> Result<()> {
    let admin = |id: &Value| {
        let mut roles = rows(after, ROLES).iter();
        roles.any(|role| role["id"] == *id && role["is_admin"] == true)
    };
    let given = rows(after, PROFILES).iter();
    let given = given.filter(|profile| admin(&profile["role_id"]));
    let given: Vec<Uuid> = given
        .filter_map(|profile| profile["id"].as_str()?.parse().ok())
        .collect();
    let left: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members WHERE active AND profile_id = ANY ($1))",
    )
    .bind(given)
    .fetch_one(company.conn())
    .await?;
    if !left && auth::has_admin(company).await? {
        return Err(Error::conflict(Reason::LastAdministrator));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::removed::put_back;
    use super::*;

    fn role(id: &str, name: &str) -> Value {
        json!({ "id": id, "name": name, "is_admin": false, "is_default": false })
    }

    fn profile(id: &str, name: &str, role: &str) -> Value {
        json!({ "id": id, "name": name, "role_id": role, "team_id": null, "builtin": null })
    }

    fn state(roles: Vec<Value>, profiles: Vec<Value>) -> SettingsState {
        SettingsState::from([(ROLES.to_owned(), roles), (PROFILES.to_owned(), profiles)])
    }

    #[test]
    fn roles_of_before_become_profiles() {
        let mut old = SettingsState::from([(
            ROLES.to_owned(),
            vec![
                json!({ "id": "a", "name": "Administrateur", "is_admin": true, "is_default": false }),
                json!({ "id": "m", "name": "Membre", "is_admin": false, "is_default": true }),
                role("s", "Ventes"),
            ],
        )]);
        upgrade(&mut old);
        let expected = json!([
            { "id": "a", "name": "Administrateur", "role_id": "a", "team_id": null, "builtin": "admin" },
            { "id": "m", "name": "Membre", "role_id": "m", "team_id": null, "builtin": "default" },
            { "id": "s", "name": "Ventes", "role_id": "s", "team_id": null, "builtin": null },
        ]);
        assert_eq!(json!(old[PROFILES]), expected);
        // Those that have some are left as they are.
        old.insert(PROFILES.to_owned(), Vec::new());
        upgrade(&mut old);
        assert!(old[PROFILES].is_empty());
    }

    #[test]
    fn a_profile_is_kept_with_its_role() {
        let before = state(
            vec![role("r", "Ventes")],
            vec![profile("p", "Vendeur", "r")],
        );
        let keep = |after: &SettingsState| removals(&before, after).remove(0).keep;
        assert_eq!(keep(&state(vec![], vec![])).unwrap().len(), 2);
        let with_role = state(vec![role("r", "Ventes")], vec![]);
        assert_eq!(keep(&with_role).unwrap().len(), 1);
    }

    #[test]
    fn the_first_profiles_had_no_team() {
        let first = json!({ "id": "p", "name": "Vendeur", "role_id": "r", "builtin": null });
        let mut old = state(vec![], vec![first]);
        upgrade(&mut old);
        assert_eq!(old[PROFILES], [profile("p", "Vendeur", "r")]);
        old.get_mut(PROFILES).unwrap()[0]["team_id"] = json!("t");
        upgrade(&mut old);
        assert_eq!(old[PROFILES][0]["team_id"], "t");
    }

    #[test]
    fn the_first_roles_let_see_everything() {
        let mut limited = role("s", "Ventes");
        limited["scopes"] = json!({ "accounts.read": "team" });
        let mut old = state(vec![role("r", "Achats"), limited.clone()], vec![]);
        upgrade(&mut old);
        assert_eq!(old[ROLES][0]["scopes"], json!({}));
        assert_eq!(old[ROLES][1], limited);
    }

    #[test]
    fn a_profile_is_kept_with_its_team_if_it_can_come_back() {
        let team = |id: &str| json!({ "id": id, "name": "Nord" });
        let mut north = profile("p", "Vendeur", "r");
        north["team_id"] = json!("t");
        let mut before = state(vec![role("r", "Ventes")], vec![north]);
        before.insert(TEAMS.to_owned(), vec![team("t")]);
        let kept = |teams: Vec<Value>| {
            let mut after = state(vec![role("r", "Ventes")], vec![]);
            after.insert(TEAMS.to_owned(), teams);
            let rows = removals(&before, &after).remove(0).keep.unwrap();
            put_back(&mut after, rows, "today");
            let own = after[PROFILES][0]["team_id"].clone();
            (after[TEAMS].len(), own)
        };
        assert_eq!(kept(vec![]), (1, json!("t")));
        assert_eq!(kept(vec![team("t")]), (1, json!("t")));
        // Another team has its name.
        assert_eq!(kept(vec![team("o")]), (1, Value::Null));
    }

    #[test]
    fn a_profile_whose_name_is_taken_cannot_be_kept() {
        let before = state(
            vec![role("r", "Ventes")],
            vec![profile("p", "Vendeur", "r")],
        );
        let keep = |after: &SettingsState| removals(&before, after).remove(0).keep;
        let taken = state(
            vec![role("r", "Ventes")],
            vec![profile("q", "Vendeur", "r")],
        );
        assert!(keep(&taken).is_none());
        // Nor if its role cannot come back.
        assert!(keep(&state(vec![role("o", "Ventes")], vec![])).is_none());
        let renamed = state(vec![role("r", "Ventes")], vec![profile("p", "Achats", "r")]);
        assert!(removals(&before, &renamed).is_empty());
    }
}
