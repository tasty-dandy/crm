//! The types of relation that a tenant sets, in its modules. They change in the production
//! too, at once: nothing in the database depends on them.

use std::collections::{BTreeSet, HashMap};

use crm_guards::GUARD;
use crm_kernel::culture::{self, Labels};
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{
    Correction, Emptied, Error, Held, Kept, Removal, Result, SettingsState, TenantTx, Whole,
    events, quoted, settings_lock,
};
use crm_schemas::BASE;
use serde_json::Value;
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{Count, Type, TypeInput, TypeUpdate};
use crate::objects::{TYPE_ARCHIVED, TYPE_CREATED, TYPE_DELETED, TYPE_RESTORED, TYPE_UPDATED};
use crate::{Reason, SET_TYPES, TYPE, TYPES};

const COLUMNS: &str = "id, module, key, labels, inverse, source, target, sources, targets,
    middle, guard, offer_guard, search_guard, archived_at";

/// What goes away with its module or with one of its objects is archived with them.
pub const SHOWN: &str = "NOT schemas.is_archived('m_' || module || '.')
    AND NOT schemas.is_archived(source) AND NOT schemas.is_archived(target)
    AND NOT COALESCE(schemas.is_archived(middle), false)";

/// Those that are archived alone too.
pub async fn all(tx: &mut TenantTx) -> Result<Vec<Type>> {
    let sql = format!("SELECT {COLUMNS} FROM relations.types WHERE {SHOWN} ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// Those that are gone with something else too.
pub async fn every(tx: &mut TenantTx) -> Result<Vec<Type>> {
    let sql = format!("SELECT {COLUMNS} FROM relations.types ORDER BY id");
    let all = sqlx::query_as(AssertSqlSafe(sql));
    Ok(all.fetch_all(tx.conn()).await?)
}

/// It does not change until the end of the transaction.
pub async fn current(tx: &mut TenantTx, id: Uuid) -> Result<Type> {
    let sql = format!("SELECT {COLUMNS} FROM relations.types WHERE id = $1 AND {SHOWN} FOR SHARE");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

async fn to_change(tx: &mut TenantTx, id: Uuid) -> Result<Type> {
    uses::lock(tx).await?;
    let sql = format!("SELECT {COLUMNS} FROM relations.types WHERE id = $1 AND {SHOWN} FOR UPDATE");
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    let found = found.fetch_optional(tx.conn()).await?;
    found.ok_or(Error::NotFound)
}

/// How many relations there are of each type now.
pub async fn counts(tx: &mut TenantTx) -> Result<HashMap<Uuid, i64>> {
    let rows: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT type_id, count(*) FROM relations.relations GROUP BY type_id")
            .fetch_all(tx.conn())
            .await?;
    Ok(rows.into_iter().collect())
}

/// Those that related records, even if none is any more: their past shows it.
pub async fn ever_used(tx: &mut TenantTx) -> Result<BTreeSet<Uuid>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT t.id FROM relations.types t
         WHERE EXISTS (SELECT FROM relations.relations r WHERE r.type_id = t.id)
            OR EXISTS (SELECT FROM relations.relations_history h
                       WHERE h.data ->> 'type_id' = t.id::text)",
    )
    .fetch_all(tx.conn())
    .await?;
    Ok(ids.into_iter().collect())
}

async fn is_used(tx: &mut TenantTx, id: Uuid) -> Result<bool> {
    Ok(ever_used(tx).await?.contains(&id))
}

/// What would refuse to set the types now, to tell it before anyone tries.
pub async fn lock(tx: &mut TenantTx) -> Result<Option<Error>> {
    Ok(match tx.context().require(SET_TYPES).err() {
        None => settings_lock(tx).await?.live,
        refused => refused,
    })
}

/// Whether a module can use what is in this block: its own, or one that it needs.
pub fn reaches(module: &str, needs: &[String], block: &str) -> bool {
    block == module || needs.iter().any(|need| need == block)
}

/// The module that one of its objects is in, if its own does not need it.
fn out_of_reach(one: &Type, needs: &[String]) -> Option<String> {
    let mut blocks = one.objects().map(crm_schemas::block_of);
    let lost = blocks.find(|block| !reaches(&one.module, needs, block));
    lost.map(str::to_owned)
}

pub async fn create(tx: &mut TenantTx, input: TypeInput) -> Result<Type> {
    uses::lock(tx).await?;
    let TypeInput { module, rest } = input;
    crm_schemas::check_module(tx, &module)
        .await
        .map_err(|error| match error {
            Error::NotFound => Error::invalid(crm_schemas::Reason::UnknownModule {
                key: module.clone(),
            })
            .on("module"),
            other => other,
        })?;
    let new = wanted(tx, Uuid::now_v7(), module, String::new(), rest).await?;
    check(tx, &new).await?;
    let language = culture::reference(tx).await?.language();
    let english = new.labels.get(culture::Language::En);
    let name = english.or(new.labels.get(language)).map(str::to_owned);
    let sql = format!(
        "INSERT INTO relations.types ({COLUMNS})
         VALUES ($1, $2, relations.new_key($2, $3), $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                 NULL)
         RETURNING {COLUMNS}"
    );
    let created: Type = sqlx::query_as(AssertSqlSafe(sql))
        .bind(new.id)
        .bind(&new.module)
        .bind(name)
        .bind(Json(&new.labels))
        .bind(Json(&new.inverse))
        .bind(&new.source)
        .bind(&new.target)
        .bind(new.sources)
        .bind(new.targets)
        .bind(&new.middle)
        .bind(&new.guard)
        .bind(&new.offer_guard)
        .bind(&new.search_guard)
        .fetch_one(tx.conn())
        .await?;
    events::record(tx, TYPE_CREATED, created.id).await?;
    Ok(created)
}

async fn wanted(
    tx: &mut TenantTx,
    id: Uuid,
    module: String,
    key: String,
    input: TypeUpdate,
) -> Result<Type> {
    let language = culture::reference(tx).await?.language();
    let given = |text: Option<String>| text.filter(|text| !text.is_empty());
    Ok(Type {
        id,
        module,
        key,
        labels: input.labels.validated("labels", language)?,
        inverse: input.inverse.validated("inverse", language)?,
        source: input.source,
        target: input.target,
        sources: input.sources,
        targets: input.targets,
        middle: given(input.middle),
        guard: given(input.guard),
        offer_guard: given(input.offer_guard),
        search_guard: given(input.search_guard),
        archived_at: None,
    })
}

/// Does nothing if it is already so.
pub async fn update(tx: &mut TenantTx, id: Uuid, input: TypeUpdate) -> Result<Type> {
    let before = to_change(tx, id).await?;
    let after = Type {
        archived_at: before.archived_at,
        ..wanted(tx, id, before.module.clone(), before.key.clone(), input).await?
    };
    if after == before {
        return Ok(before);
    }
    let objects = |one: &Type| one.objects().map(str::to_owned).collect::<Vec<_>>();
    if objects(&after) != objects(&before) && is_used(tx, id).await? {
        let field = match () {
            () if after.source != before.source => "source",
            () if after.target != before.target => "target",
            () => "middle",
        };
        return Err(Error::conflict(Reason::RelationObjectsFixed).on(field));
    }
    check(tx, &after).await?;
    // Nobody relates any record meanwhile: they hold the type.
    for (side, was, now) in [
        ("targets", before.targets, after.targets),
        ("sources", before.sources, after.sources),
    ] {
        if was == now || now == Count::Many {
            continue;
        }
        let count: i64 = sqlx::query_scalar(AssertSqlSafe(several(side, &format!("'{id}'"))))
            .fetch_one(tx.conn())
            .await?;
        if count > 0 {
            return Err(Error::conflict(Reason::SeveralRelations { count }).on(side));
        }
    }
    let sql = format!(
        "UPDATE relations.types
         SET labels = $2, inverse = $3, source = $4, target = $5, sources = $6, targets = $7,
             middle = $8, guard = $9, offer_guard = $10, search_guard = $11
         WHERE id = $1 RETURNING {COLUMNS}"
    );
    let saved = sqlx::query_as(AssertSqlSafe(sql))
        .bind(id)
        .bind(Json(&after.labels))
        .bind(Json(&after.inverse))
        .bind(&after.source)
        .bind(&after.target)
        .bind(after.sources)
        .bind(after.targets)
        .bind(&after.middle)
        .bind(&after.guard)
        .bind(&after.offer_guard)
        .bind(&after.search_guard)
        .fetch_one(tx.conn())
        .await?;
    events::record(tx, TYPE_UPDATED, id).await?;
    Ok(saved)
}

/// The query that counts the records with several others, when they are to have only one on
/// this side. `ids`: the types, in SQL.
fn several(side: &str, ids: &str) -> String {
    let column = alone(side);
    format!(
        "SELECT count(*) FROM (SELECT FROM relations.relations WHERE type_id IN ({ids})
                               GROUP BY {column} HAVING count(*) > 1) several"
    )
}

/// The column of the record that is to have only one on this side.
fn alone(side: &str) -> &'static str {
    match side {
        "targets" => "source_id",
        _ => "target_id",
    }
}

/// The statement that only leaves the oldest one to such records.
fn only_first(side: &str, id: &str) -> String {
    let column = alone(side);
    format!(
        "DELETE FROM relations.relations r WHERE type_id = {id}
             AND EXISTS (SELECT FROM relations.relations other
                         WHERE other.type_id = r.type_id AND other.{column} = r.{column}
                             AND (other.created_at, other.id) < (r.created_at, r.id));"
    )
}

/// Its relations stay, and nobody adds any. Does nothing if it is already so.
pub async fn set_archived(tx: &mut TenantTx, id: Uuid, archived: bool) -> Result<Type> {
    let before = to_change(tx, id).await?;
    if before.archived_at.is_some() == archived {
        return Ok(before);
    }
    if !archived {
        check(tx, &before).await?;
    }
    let sql = format!(
        "UPDATE relations.types SET archived_at = CASE WHEN $2 THEN now() END
         WHERE id = $1 RETURNING {COLUMNS}"
    );
    let saved = sqlx::query_as(AssertSqlSafe(sql)).bind(id).bind(archived);
    let saved = saved.fetch_one(tx.conn()).await?;
    let event = if archived {
        TYPE_ARCHIVED
    } else {
        TYPE_RESTORED
    };
    events::record(tx, event, id).await?;
    Ok(saved)
}

pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    to_change(tx, id).await?;
    if is_used(tx, id).await? {
        return Err(Error::conflict(Reason::RelationTypeUsed));
    }
    sqlx::query("DELETE FROM relations.types WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, TYPE_DELETED, id).await
}

/// What it uses exists, within the reach of its module, and nothing else has its names.
async fn check(tx: &mut TenantTx, one: &Type) -> Result<()> {
    let records = tx.records().await?;
    let unknown = |object: &str| !records.iter().any(|record| record.object.name == object);
    let sides = [("source", Some(&one.source)), ("target", Some(&one.target))];
    for (field, object) in sides.into_iter().chain([("middle", one.middle.as_ref())]) {
        if object.is_some_and(|object| unknown(object)) {
            return Err(Error::invalid(crm_schemas::Reason::UnknownObject).on(field));
        }
    }
    if let Some(middle) = &one.middle
        && crm_schemas::block_of(middle) == BASE
    {
        return Err(Error::invalid(Reason::MiddleNotOwn).on("middle"));
    }
    let needs = crm_schemas::needs_of(tx, &one.module).await?;
    if let Some(module) = out_of_reach(one, &needs) {
        let is_out = |object: &str| crm_schemas::block_of(object) == module;
        let field = match () {
            () if is_out(&one.source) => "source",
            () if is_out(&one.target) => "target",
            () => "middle",
        };
        return Err(Error::invalid(Reason::RelationOutOfReach { module }).on(field));
    }
    for (field, key, object, other) in [
        ("guard", &one.guard, &one.source, None),
        ("offer_guard", &one.offer_guard, &one.source, None),
        (
            "search_guard",
            &one.search_guard,
            &one.target,
            Some(&*one.source),
        ),
    ] {
        if let Some(key) = key {
            let checked = crm_guards::check(tx, key, object, other).await;
            checked.map_err(|error| error.on(field))?;
        }
    }
    check_names(tx, one).await
}

/// Two types of a module between the same objects are never called the same, whichever way
/// they are read from the same side.
async fn check_names(tx: &mut TenantTx, one: &Type) -> Result<()> {
    for (field, labels, other, turned) in [
        ("labels", &one.labels, "labels", false),
        ("labels", &one.labels, "inverse", true),
        ("inverse", &one.inverse, "inverse", false),
        ("inverse", &one.inverse, "labels", true),
    ] {
        let (source, target) = match turned {
            false => (&one.source, &one.target),
            true => (&one.target, &one.source),
        };
        let taken: Option<(String, String)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT language, theirs.value
             FROM relations.types t, jsonb_each_text(t.{other}) theirs (language, value)
             JOIN jsonb_each_text($1) ours (language, value) USING (language)
             WHERE t.module = $2 AND t.source = $3 AND t.target = $4 AND t.id <> $5
                 AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
             LIMIT 1"
        )))
        .bind(Json(labels))
        .bind(&one.module)
        .bind(source)
        .bind(target)
        .bind(one.id)
        .fetch_optional(tx.conn())
        .await?;
        if let Some((language, name)) = taken {
            let error = Error::conflict(Reason::RelationTypeExists { name });
            return Err(error.on(format!("{field}.{language}")));
        }
    }
    Ok(())
}

fn usage(one: Type) -> Usage {
    Usage {
        object: TYPE,
        id: one.id,
        labels: one.labels,
    }
}

/// The types that rely on a guard, or on another module than theirs.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, GUARD | MODULE) {
        return Ok(Vec::new());
    }
    let relies = |one: &Type| match setting.kind {
        GUARD => one.guards().any(|key| key == setting.key),
        _ => {
            let mut blocks = one.objects().map(crm_schemas::block_of);
            one.module == setting.within && blocks.any(|block| block == setting.key)
        }
    };
    let all = all(tx).await?.into_iter();
    Ok(all.filter(relies).map(usage).collect())
}

/// Those that lost a guard.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let all = all(tx).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let guards = crm_guards::all(tx).await?;
    let is_about = |key: &Option<String>, object: &str, other: Option<&str>| {
        key.as_ref().is_none_or(|key| {
            let mut guards = guards.iter();
            guards.any(|guard| {
                guard.key == *key
                    && guard.object == object
                    && (guard.other.is_none() || guard.other.as_deref() == other)
            })
        })
    };
    let is_sound = |one: &Type| {
        is_about(&one.guard, &one.source, None)
            && is_about(&one.offer_guard, &one.source, None)
            && is_about(&one.search_guard, &one.target, Some(&one.source))
    };
    let lost = all.into_iter().filter(|one| !is_sound(one));
    Ok(lost.map(usage).collect())
}

fn types_in(settings: &SettingsState) -> Result<Vec<Type>> {
    let rows = settings.get(TYPES).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// Refuses settings where a type lacks its module, an object or a guard, or uses a module
/// that its own does not need.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let all = types_in(settings)?;
    if all.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let objects = crm_schemas::objects_in(settings);
    let guards = settings.get("guards.guards").into_iter().flatten();
    let guards: BTreeSet<_> = guards.filter_map(|row| row["key"].as_str()).collect();
    for one in all {
        let missing = |needed: String| {
            let name = one.labels.clone();
            Error::conflict(crm_schemas::Reason::NeededModuleMissing { name, needed })
        };
        let Some(needs) = needs.get(&one.module) else {
            return Err(missing(one.module.clone()));
        };
        if let Some(needed) = out_of_reach(&one, needs) {
            return Err(missing(needed));
        }
        let is_there = |object: &str| {
            crm_schemas::block_of(object) == BASE || objects.iter().any(|(_, name)| name == object)
        };
        if let Some(lost) = one.objects().find(|object| !is_there(object)) {
            return Err(missing(crm_schemas::block_of(lost).to_owned()));
        }
        if one.guards().any(|key| !guards.contains(key)) {
            return Err(Error::conflict(Reason::RelationGuardMissing {
                name: one.labels.clone(),
            }));
        }
    }
    Ok(())
}

/// Those of a module go away with it, and those on an object with this one.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    if let Some(rows) = state.get_mut(TYPES) {
        rows.retain(|row| !goes_with(row, whole));
    }
}

fn goes_with(row: &Value, whole: &Whole) -> bool {
    let has = |column: &str| row[column].as_str().is_some_and(|name| whole.has(name));
    row["module"]
        .as_str()
        .is_some_and(|key| whole.is_module(key))
        || ["source", "target", "middle"].into_iter().any(has)
}

fn rows<'a>(state: &'a SettingsState) -> impl Iterator<Item = &'a Value> + use<'a> {
    state.get(TYPES).into_iter().flatten()
}

/// The type of the version that has the place of this one, which is no longer there.
fn replacing<'a>(row: &Value, after: &'a SettingsState) -> Option<&'a Value> {
    let same = |column: &str, other: &Value| other[column] == row[column];
    rows(after).find(|other| same("module", other) && same("key", other))
}

fn gone<'a>(before: &'a SettingsState, after: &'a SettingsState) -> Vec<&'a Value> {
    let left = |row: &&Value| !rows(after).any(|other| other["id"] == row["id"]);
    rows(before).filter(left).collect()
}

/// Between the same records, with the same object in the middle.
fn is_alike(one: &Value, other: &Value) -> bool {
    ["source", "target", "middle"]
        .into_iter()
        .all(|column| one[column] == other[column])
}

/// The relations of a type go to the one that takes its place.
pub fn restructure(before: &SettingsState, after: &SettingsState) -> Vec<String> {
    let all = gone(before, after).into_iter().filter_map(|row| {
        let new = replacing(row, after).filter(|new| is_alike(row, new))?;
        let (old, new) = (row["id"].as_str()?, new["id"].as_str()?);
        Some(format!(
            "UPDATE relations.relations SET type_id = {} WHERE type_id = {};",
            quoted(new),
            quoted(old)
        ))
    });
    all.collect()
}

/// The types that go away while records are related with them, and those whose objects
/// change.
pub fn removals(before: &SettingsState, after: &SettingsState) -> Vec<Removal> {
    let left = gone(before, after).into_iter().filter_map(|row| {
        let new = replacing(row, after);
        (!new.is_some_and(|new| is_alike(row, new))).then_some((row, new.is_none()))
    });
    let changed = rows(before).filter_map(|row| {
        let now = rows(after).find(|other| other["id"] == row["id"])?;
        (!is_alike(row, now)).then_some((row, false))
    });
    left.chain(changed)
        .filter_map(|(row, can_stay)| {
            let id = quoted(row["id"].as_str()?);
            let removal = Removal::new(row, Held::Part)?
                .used(format!(
                    "SELECT count(*) FROM relations.relations WHERE type_id = {id}"
                ))
                .erase(format!(
                    "DELETE FROM relations.relations WHERE type_id = {id};"
                ));
            Some(match can_stay {
                true => removal.keeping(vec![Kept::archived(TYPES, row.clone())]),
                false => removal,
            })
        })
        .collect()
}

/// What the records of others lose with something that goes away as a whole.
pub fn lost_with(before: &SettingsState, whole: &Whole) -> Vec<(Emptied, String)> {
    let ids = rows(before).filter(|row| goes_with(row, whole));
    let ids: Vec<_> = ids
        .filter_map(|row| row["id"].as_str())
        .map(quoted)
        .collect();
    if ids.is_empty() {
        return Vec::new();
    }
    let emptied = Emptied {
        table: crate::RELATIONS.to_owned(),
        labels: Labels::from(crate::NAMES),
        one: None,
        apart: false,
    };
    let count = format!(
        "SELECT count(*) FROM relations.relations WHERE type_id IN ({})",
        ids.join(", ")
    );
    vec![(emptied, count)]
}

/// The types that only let one where some records have several.
pub fn corrections(before: &SettingsState, after: &SettingsState) -> Vec<Correction> {
    let mut all = Vec::new();
    for row in rows(after) {
        let was = rows(before).find(|other| other["id"] == row["id"]);
        let was = was.or_else(|| replacing(row, before));
        let (Some(was), Some(id)) = (was, row["id"].as_str()) else {
            continue;
        };
        let Some(old) = was["id"].as_str().filter(|_| is_alike(was, row)) else {
            continue;
        };
        let sides = ["targets", "sources"].into_iter();
        let fewer = sides.filter(|side| was[*side] == "many" && row[*side] == "one");
        let fewer: Vec<_> = fewer.collect();
        if !fewer.is_empty() {
            let old = quoted(old);
            let counts = fewer.iter().map(|side| several(side, &old)).collect();
            let first = fewer.iter().map(|side| only_first(side, &old)).collect();
            all.push(Correction::several_values(id, counts).erase(first));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(id: &str, source: &str, targets: &str) -> Value {
        json!({ "id": id, "module": "sales", "key": "brought_by", "source": source,
                "target": "contact", "middle": null, "sources": "many", "targets": targets })
    }

    fn state(rows: Vec<Value>) -> SettingsState {
        SettingsState::from([(TYPES.to_owned(), rows)])
    }

    #[test]
    fn relations_go_to_the_type_that_takes_the_place_of_theirs() {
        let before = state(vec![row("old", "account", "many")]);
        let after = state(vec![row("new", "account", "many")]);
        let moved = restructure(&before, &after);
        assert_eq!(moved.len(), 1);
        assert!(moved[0].contains("SET type_id = 'new' WHERE type_id = 'old'"));
        assert!(removals(&before, &after).is_empty());
    }

    #[test]
    fn they_are_lost_when_it_is_between_other_objects() {
        let before = state(vec![row("old", "account", "many")]);
        let after = state(vec![row("new", "contact", "many")]);
        assert!(restructure(&before, &after).is_empty());
        assert_eq!(removals(&before, &after).len(), 1);
        assert_eq!(removals(&before, &state(Vec::new())).len(), 1);
    }

    #[test]
    fn only_one_is_counted_where_there_could_be_several() {
        let before = state(vec![row("old", "account", "many")]);
        let after = |targets| state(vec![row("new", "account", targets)]);
        assert_eq!(corrections(&before, &after("one")).len(), 1);
        assert!(corrections(&before, &after("many")).is_empty());
    }
}
