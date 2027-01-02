//! The rules, as settings of the company.

use std::collections::BTreeSet;

use crm_guards::{GUARD, Guard};
use crm_kernel::acts::{self, ARCHIVE, CREATE, EDIT, MERGE, RESTORE};
use crm_kernel::auth::{self, ROLE};
use crm_kernel::culture::{self, Labels};
use crm_kernel::records::RecordType;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, SettingsState, TenantTx, events};
use serde::Deserialize;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::asked::{self, Offer};
use crate::model::{Rule, RuleInput, RuleUpdate};
use crate::objects::{RULE_CREATED, RULE_DELETED, RULE_UPDATED};
use crate::{RULE, RULES, Reason};

const COLUMNS: &str = "id, object, key, labels, action, fields, guard, message, roles";

const SHOWN: &str = "NOT schemas.is_archived(object)";

/// Kinds of settings that a rule can rely on, besides a guard and a role.
const PROPERTY: &str = "schema.field";
const WIDGET: &str = "widget";

/// Starts the action of a button: the key of its widget follows.
pub const BUTTON: &str = "button_";

/// Not those of what is archived: nobody does anything to its records.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Rule>> {
    let sql = format!("SELECT {COLUMNS} FROM refusals.rules WHERE {SHOWN} ORDER BY object, id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// Those that refuse this action on this type of record.
pub async fn about(tx: &mut TenantTx, object: &str, action: &str) -> Result<Vec<Rule>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM refusals.rules WHERE object = $1 AND action = $2 ORDER BY id"
    );
    let all = sqlx::query_as(AssertSqlSafe(sql)).bind(object).bind(action);
    Ok(all.fetch_all(tx.conn()).await?)
}

pub async fn get(tx: &mut TenantTx, id: Uuid) -> Result<Rule> {
    let sql = format!("SELECT {COLUMNS} FROM refusals.rules WHERE id = $1 AND {SHOWN}");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

/// This type of record.
pub async fn record(tx: &mut TenantTx, object: &str) -> Result<RecordType> {
    let records = tx.records().await?;
    let found = records.iter().find(|one| one.object.name == object);
    let unknown = || Error::invalid(crm_schemas::Reason::UnknownObject).on("object");
    found.cloned().ok_or_else(unknown)
}

pub async fn create(tx: &mut TenantTx, input: RuleInput) -> Result<Rule> {
    uses::lock(tx).await?;
    let RuleInput { object, rest } = input;
    let rule = wanted(tx, Uuid::now_v7(), object, String::new(), rest).await?;
    let language = culture::reference(tx).await?.language();
    let english = rule.labels.get(culture::Language::En);
    let name = english.or(rule.labels.get(language)).map(str::to_owned);
    let sql = format!(
        "INSERT INTO refusals.rules ({COLUMNS})
         VALUES ($1, $2, refusals.new_key($2, $3), $4, $5, $6, $7, $8, $9) RETURNING {COLUMNS}"
    );
    let saved: Rule = sqlx::query_as(AssertSqlSafe(sql))
        .bind(rule.id)
        .bind(&rule.object)
        .bind(name)
        .bind(Json(&rule.labels))
        .bind(&rule.action)
        .bind(&rule.fields)
        .bind(&rule.guard)
        .bind(Json(&rule.message))
        .bind(&rule.roles)
        .fetch_one(tx.conn())
        .await?;
    events::record(tx, RULE_CREATED, saved.id).await?;
    Ok(saved)
}

/// Does nothing if it is already so.
pub async fn update(tx: &mut TenantTx, id: Uuid, input: RuleUpdate) -> Result<Rule> {
    uses::lock(tx).await?;
    let before = get(tx, id).await?;
    let rule = wanted(tx, id, before.object, before.key, input).await?;
    let sql = format!(
        "UPDATE refusals.rules
         SET labels = $2, action = $3, fields = $4, guard = $5, message = $6, roles = $7
         WHERE id = $1 RETURNING {COLUMNS}"
    );
    let saved = sqlx::query_as(AssertSqlSafe(sql))
        .bind(id)
        .bind(Json(&rule.labels))
        .bind(&rule.action)
        .bind(&rule.fields)
        .bind(&rule.guard)
        .bind(Json(&rule.message))
        .bind(&rule.roles)
        .fetch_one(tx.conn())
        .await?;
    events::record(tx, RULE_UPDATED, id).await?;
    Ok(saved)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    get(tx, id).await?;
    sqlx::query("DELETE FROM refusals.rules WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, RULE_DELETED, id).await
}

/// The rule that someone asks for, checked. To call once [`uses::lock`] is held: what it
/// relies on does not go away before it is saved.
async fn wanted(
    tx: &mut TenantTx,
    id: Uuid,
    object: String,
    key: String,
    input: RuleUpdate,
) -> Result<Rule> {
    let record = record(tx, &object).await?;
    let language = culture::reference(tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let offer = Offer::of(tx, &record).await?;
    let missing = |field: &str| Error::invalid(Common::Required).on(field);
    if input.action.is_empty() {
        return Err(missing("action"));
    }
    if !offer.has_action(&input.action) {
        return Err(Error::invalid(Reason::UnknownRefusedAction).on("action"));
    }
    let mut fields = match input.action == EDIT {
        true => input.fields,
        false => Vec::new(),
    };
    fields.sort_unstable();
    fields.dedup();
    if fields.iter().any(|field| !offer.has_field(field)) {
        return Err(Error::invalid(Reason::UnknownRefusedField).on("fields"));
    }
    if input.guard.is_empty() {
        return Err(missing("guard"));
    }
    let checked = crm_guards::check(tx, &input.guard, &object, other(&input.action, &object)).await;
    checked.map_err(|error| error.on("guard"))?;
    let message = input.message.validated("message", language)?;
    let mut roles = input.roles;
    roles.sort_unstable();
    roles.dedup();
    auth::check_roles(tx, &roles).await?;
    check_labels(tx, &object, &labels, id).await?;
    Ok(Rule {
        id,
        object,
        key,
        labels,
        action: input.action,
        fields,
        guard: input.guard,
        message,
        roles,
    })
}

/// Two rules on the same type of record never have the same name.
async fn check_labels(
    tx: &mut TenantTx,
    object: &str,
    labels: &Labels,
    except: Uuid,
) -> Result<()> {
    let taken: Option<(String, String)> = sqlx::query_as(
        "SELECT language, theirs.value
         FROM refusals.rules, jsonb_each_text(labels) theirs (language, value)
         JOIN jsonb_each_text($1) ours (language, value) USING (language)
         WHERE object = $2 AND id <> $3
             AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
         LIMIT 1",
    )
    .bind(Json(labels))
    .bind(object)
    .bind(except)
    .fetch_optional(tx.conn())
    .await?;
    match taken {
        None => Ok(()),
        Some((language, name)) => {
            let error = Error::conflict(Reason::RefusalRuleExists { name });
            Err(error.on(format!("labels.{language}")))
        }
    }
}

fn usage(rule: Rule) -> Usage {
    Usage {
        object: RULE,
        id: rule.id,
        labels: rule.labels,
    }
}

/// The rules that rely on a guard, a field, a role or a button.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, GUARD | PROPERTY | ROLE | WIDGET) {
        return Ok(Vec::new());
    }
    let mut rules = all(tx).await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let of_table: BTreeSet<&str> = match setting.kind {
        PROPERTY => {
            let records = tx.records().await?;
            let within = |one: &&RecordType| {
                let properties = one.object.properties;
                properties.is_some_and(|one| one.target == setting.within)
            };
            let found = records.iter().filter(within);
            found.map(|one| one.object.name).collect()
        }
        _ => BTreeSet::new(),
    };
    let role: Option<Uuid> = setting.key.parse().ok();
    rules.retain(|rule| match setting.kind {
        GUARD => rule.guard == setting.key,
        ROLE => role.is_some_and(|role| rule.roles.contains(&role)),
        WIDGET => rule.action.strip_prefix(BUTTON) == Some(setting.key),
        _ => {
            let field = asked::property(setting.key);
            of_table.contains(rule.object.as_str()) && rule.fields.contains(&field)
        }
    });
    Ok(rules.into_iter().map(usage).collect())
}

/// Whether a rule can be read as it is: its guard, its action and its fields are there.
pub fn is_sound(rule: &Rule, guards: &[Guard], offer: &Offer) -> bool {
    let mut guards = guards.iter();
    offer.has_action(&rule.action)
        && rule.fields.iter().all(|field| offer.has_field(field))
        && guards.any(|guard| {
            let other = other(&rule.action, &rule.object);
            guard.key == rule.guard
                && guard.object == rule.object
                && (guard.other.is_none() || guard.other.as_deref() == other)
        })
}

/// Those that lost something.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let rules = all(tx).await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let guards = crm_guards::all(tx).await?;
    let mut lost = Vec::new();
    let mut offer: Option<(String, Offer)> = None;
    for rule in rules {
        let known = offer.take().filter(|(object, _)| *object == rule.object);
        let (object, here) = match known {
            Some(known) => known,
            None => {
                let record = record(tx, &rule.object).await?;
                (rule.object.clone(), Offer::of(tx, &record).await?)
            }
        };
        let sound = is_sound(&rule, &guards, &here);
        offer = Some((object, here));
        if !sound {
            lost.push(usage(rule));
        }
    }
    Ok(lost)
}

/// Refuses settings where a rule lacks its guard.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let guards = settings.get("guards.guards").into_iter().flatten();
    let guards: BTreeSet<_> = guards.filter_map(|row| row["key"].as_str()).collect();
    for row in settings.get(RULES).into_iter().flatten() {
        let rule = Rule::deserialize(row)?;
        if !guards.contains(rule.guard.as_str()) {
            return Err(Error::conflict(Reason::RefusalGuardMissing {
                name: rule.labels,
            }));
        }
    }
    Ok(())
}

/// Every record has these.
pub const OF_ALL: [&str; 5] = [CREATE, EDIT, ARCHIVE, RESTORE, MERGE];

/// The type of the other record that an action is about: its rules can compare them.
pub fn other<'a>(action: &str, object: &'a str) -> Option<&'a str> {
    (action == MERGE).then_some(object)
}

/// Keys and names of its buttons.
pub async fn buttons(tx: &mut TenantTx, object: &str) -> Result<Vec<(String, Labels)>> {
    acts::of_modules(tx, object).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_version_has_the_guard_of_its_rules() {
        let rule = json!({ "id": Uuid::nil(), "object": "account", "key": "blocked",
                           "labels": { "fr": "Client bloqué" }, "action": "create",
                           "fields": [], "guard": "is_blocked", "message": { "fr": "Non." },
                           "roles": [] });
        let guard = json!({ "key": "is_blocked" });
        let state = |guards| {
            SettingsState::from([
                (RULES.to_owned(), vec![rule.clone()]),
                ("guards.guards".to_owned(), guards),
            ])
        };
        assert!(check_settings(&state(vec![guard])).is_ok());
        assert!(check_settings(&state(Vec::new())).is_err());
    }
}
