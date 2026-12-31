//! The rules that a tenant sets on its events.

use std::collections::{BTreeMap, HashMap, HashSet};

use crm_guards::{Catalogue, GUARD};
use crm_kernel::culture::Labels;
use crm_kernel::records::EXTENDED;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Error, Reason as Common, Result, SettingsState, TenantTx, Whole, events};
use crm_presets::Fill;
use crm_schemas::{BusinessEvent, Definition, Field, SENT};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use sqlx::types::Json;
use uuid::Uuid;

use crate::choices::{self, Source, is_in_reach, source};
use crate::objects::{RULE_CREATED, RULE_DELETED, RULE_UPDATED};
use crate::rule::{DateRuleInput, Rule};
use crate::{RULE, RULES, Reason};

pub const COLUMNS: &str = "id, module, event, object, field, labels, amount, unit, side, at, \
                           timezone_of, timezone_link, guard, when_past, values, version";

/// Kind of a property among the settings that others use.
const PROPERTY: &str = "schema.field";

pub async fn all(tx: &mut TenantTx) -> Result<Vec<Rule>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM agenda.rules r WHERE agenda.is_live(module, object) ORDER BY id"
    );
    Ok(sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(tx.conn())
        .await?)
}

/// One that is not archived.
pub async fn find(tx: &mut TenantTx, id: Uuid) -> Result<Rule> {
    let sql = format!(
        "SELECT {COLUMNS} FROM agenda.rules r WHERE id = $1 AND agenda.is_live(module, object)"
    );
    let found = sqlx::query_as(AssertSqlSafe(sql)).bind(id);
    found
        .fetch_optional(tx.conn())
        .await?
        .ok_or(Error::NotFound)
}

/// The event of a rule, with its fields.
pub async fn event(tx: &mut TenantTx, key: &str) -> Result<(BusinessEvent, Definition)> {
    let found = crm_schemas::event_with_fields(tx, key).await?;
    found.ok_or(Error::NotFound)
}

pub async fn create(tx: &mut TenantTx, key: &str, input: DateRuleInput) -> Result<Rule> {
    let (event, fields) = event(tx, key).await?;
    let input = input.validated()?;
    let labels = check(tx, &event, &fields, &input).await?;
    let created = write(tx, (Uuid::now_v7(), 1), &event, labels, input).await?;
    events::record(tx, RULE_CREATED, created.id).await?;
    Ok(created)
}

/// `version`: the one that was read.
pub async fn update(
    tx: &mut TenantTx,
    id: Uuid,
    version: i32,
    input: DateRuleInput,
) -> Result<Rule> {
    let before = find(tx, id).await?;
    if before.version != version {
        let last = events::history(tx, id, None, 1).await?;
        let by = last.into_iter().next().and_then(|event| event.actor_name);
        return Err(Error::conflict(Reason::DateRuleChanged { by }));
    }
    let (event, fields) = event(tx, &before.event).await?;
    let input = input.validated()?;
    let labels = check(tx, &event, &fields, &input).await?;
    let saved = write(tx, (id, version + 1), &event, labels, input).await?;
    events::record(tx, RULE_UPDATED, id).await?;
    Ok(saved)
}

/// Nothing leaves any more for the records that waited.
pub async fn delete(tx: &mut TenantTx, id: Uuid) -> Result<()> {
    find(tx, id).await?;
    sqlx::query("DELETE FROM agenda.rules WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    events::record(tx, RULE_DELETED, id).await
}

async fn write(
    tx: &mut TenantTx,
    (id, version): (Uuid, i32),
    event: &BusinessEvent,
    labels: Labels,
    input: DateRuleInput,
) -> Result<Rule> {
    let place = input.timezone;
    let (of, link) = place.map_or((None, None), |place| (Some(place.object), place.link));
    let sql = format!(
        "INSERT INTO agenda.rules AS r ({COLUMNS})
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
         ON CONFLICT (id) DO UPDATE
             SET object = EXCLUDED.object, field = EXCLUDED.field, labels = EXCLUDED.labels,
                 amount = EXCLUDED.amount, unit = EXCLUDED.unit, side = EXCLUDED.side,
                 at = EXCLUDED.at, timezone_of = EXCLUDED.timezone_of,
                 timezone_link = EXCLUDED.timezone_link, guard = EXCLUDED.guard,
                 when_past = EXCLUDED.when_past, values = EXCLUDED.values,
                 version = EXCLUDED.version
         RETURNING {COLUMNS}"
    );
    Ok(sqlx::query_as(AssertSqlSafe(sql))
        .bind(id)
        .bind(&event.module)
        .bind(&event.key)
        .bind(input.object)
        .bind(input.field)
        .bind(Json(labels))
        .bind(input.amount)
        .bind(input.unit)
        .bind(input.side)
        .bind(input.at)
        .bind(of)
        .bind(link)
        .bind(input.guard)
        .bind(input.when_past)
        .bind(Json(input.values))
        .bind(version)
        .fetch_one(tx.conn())
        .await?)
}

/// What it leads to exists, and its module can use it. Gives the name of the date.
async fn check(
    tx: &mut TenantTx,
    event: &BusinessEvent,
    fields: &Definition,
    input: &DateRuleInput,
) -> Result<Labels> {
    // Nothing that it relies on goes away meanwhile.
    uses::lock(tx).await?;
    let object = input.object.as_str();
    let catalogue = Catalogue::load(tx).await?;
    if let Err(reason) = catalogue.record(object) {
        return Err(Error::invalid(reason).on("object"));
    }
    let needs = crm_schemas::needs_of(tx, &event.module).await?;
    if !is_in_reach(&event.module, &needs, object) {
        let module = crm_schemas::block_of(object).to_owned();
        return Err(Error::invalid(Reason::DateOutOfReach { module }).on("object"));
    }
    let mut dates = choices::dates(&catalogue, object);
    let date = dates.find(|date| date.key == input.field);
    let date = date.ok_or_else(|| Error::invalid(Reason::UnknownDate).on("field"))?;
    if let Some(place) = &input.timezone {
        let located = choices::located(tx).contains_key(place.object.as_str());
        let there = choices::column_to(&catalogue, object, place);
        if !located || there.is_err() {
            return Err(Error::invalid(Reason::NoAddressThere).on("timezone"));
        }
    }
    if let Some(guard) = &input.guard {
        let checked = crm_guards::check(tx, guard, object, None).await;
        checked.map_err(|error| error.on("guard"))?;
    }
    check_values(&catalogue, fields, input)?;
    Ok(date.labels.clone())
}

/// Every field that the event requires has something, that suits it.
fn check_values(catalogue: &Catalogue, fields: &Definition, input: &DateRuleInput) -> Result<()> {
    let on = |error: Error, key: &str| error.on(format!("values.{key}"));
    let known: HashMap<&str, &Field> = fields
        .active_fields()
        .map(|field| (field.key.as_str(), field))
        .collect();
    if let Some(key) = input.values.keys().find(|key| !known.contains_key(&***key)) {
        return Err(on(Error::invalid(Reason::UnknownEventField), key));
    }
    for (key, field) in &known {
        if field.required && !input.values.contains_key(*key) {
            return Err(on(Error::invalid(Common::Required), key));
        }
    }
    for (key, fill) in &input.values {
        match fill {
            Fill::Constant { value } => {
                let value = Map::from_iter([(key.clone(), value.clone())]);
                let checked = fields.validate_some(&value, &Map::new());
                checked.map_err(|error| on(error, key))?;
            }
            Fill::Copy { source }
                if choices::is_suited(catalogue, &input.object, source, known[&**key]) => {}
            _ => return Err(on(Error::invalid(Reason::DateValueUnsuited), key)),
        }
    }
    Ok(())
}

impl Rule {
    fn sources(&self) -> impl Iterator<Item = Source<'_>> {
        self.values.values().filter_map(|fill| match fill {
            Fill::Copy { source: key } => source(key),
            _ => None,
        })
    }

    /// The properties that it reads or fills in, each with the name of its table in the
    /// schemas.
    fn properties(&self, catalogue: &Catalogue) -> HashSet<(String, String)> {
        let of = |object: &str, key: &str| {
            let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
            let record = catalogue.record(object).ok()?;
            let target = record.object.properties.as_ref()?.target;
            Some((target.to_owned(), key.to_owned()))
        };
        let mut used = HashSet::new();
        used.extend(of(&self.object, &self.field));
        let link = self.timezone_link.as_deref();
        used.extend(link.and_then(|link| of(&self.object, link)));
        for source in self.sources() {
            used.extend(source.link.and_then(|link| of(&self.object, link)));
            let place = choices::place_of(catalogue, &self.object, &source);
            used.extend(place.and_then(|(object, _)| of(&object, source.key)));
        }
        used
    }

    fn usage(self) -> Usage {
        Usage {
            object: RULE,
            id: self.id,
            labels: self.labels,
        }
    }
}

/// The rules that rely on a setting.
pub async fn relying_on(tx: &mut TenantTx, setting: &Setting<'_>) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, PROPERTY | GUARD | SENT | MODULE) {
        return Ok(Vec::new());
    }
    let mut rules = all(tx).await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    match setting.kind {
        PROPERTY => {
            let catalogue = Catalogue::load(tx).await?;
            let asked = (setting.within.to_owned(), setting.key.to_owned());
            // The fields of an event are in a schema of its own.
            let of_event = setting.within.rsplit_once(".event:").map(|(_, key)| key);
            rules.retain(|rule| match of_event {
                Some(event) => rule.event == event && rule.values.contains_key(setting.key),
                None => rule.properties(&catalogue).contains(&asked),
            });
        }
        GUARD => rules.retain(|rule| rule.guard.as_deref() == Some(setting.key)),
        SENT => rules.retain(|rule| rule.event == setting.key),
        _ => rules.retain(|rule| {
            rule.module == setting.within && crm_schemas::block_of(&rule.object) == setting.key
        }),
    }
    Ok(rules.into_iter().map(Rule::usage).collect())
}

/// Those that lost something they lead to.
pub async fn unsound(tx: &mut TenantTx) -> Result<Vec<Usage>> {
    let rules = all(tx).await?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let catalogue = Catalogue::load(tx).await?;
    let located = choices::located(tx);
    let guards = "SELECT key, object FROM guards.guards";
    let guards: HashMap<String, String> = sqlx::query_as(guards)
        .fetch_all(tx.conn())
        .await?
        .into_iter()
        .collect();
    let mut events: BTreeMap<String, Option<Definition>> = BTreeMap::new();
    let mut lost = Vec::new();
    for rule in rules {
        if !events.contains_key(&rule.event) {
            let found = crm_schemas::event_with_fields(tx, &rule.event).await?;
            events.insert(rule.event.clone(), found.map(|(_, fields)| fields));
        }
        let object = rule.object.as_str();
        let is_there = catalogue.record(object).is_ok()
            && choices::dates(&catalogue, object).any(|date| date.key == rule.field);
        let guarded = rule.guard.as_ref();
        let guarded = guarded.is_none_or(|key| guards.get(key) == Some(&rule.object));
        let placed = rule.place().is_none_or(|place| {
            located.contains_key(place.object.as_str())
                && choices::column_to(&catalogue, object, &place).is_ok()
        });
        let filled = events[&rule.event].as_ref().is_some_and(|fields| {
            let input = rule.clone().into_input();
            check_values(&catalogue, fields, &input).is_ok()
        });
        if !(is_there && guarded && placed && filled) {
            lost.push(rule.usage());
        }
    }
    Ok(lost)
}

/// Refuses settings where a rule lacks its module or its event, or is about records that
/// this module does not need.
pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let rows = settings.get(RULES).cloned().unwrap_or_default();
    if rows.is_empty() {
        return Ok(());
    }
    let needs = crm_schemas::needs_in(settings)?;
    let events = crm_schemas::events_in(settings);
    for rule in serde_json::from_value::<Vec<Rule>>(Value::Array(rows))? {
        let missing = |needed: String, name: Labels| {
            Error::conflict(crm_schemas::Reason::NeededModuleMissing { name, needed })
        };
        let Some(needs) = needs.get(&rule.module) else {
            return Err(missing(rule.module, rule.labels));
        };
        if events.get(rule.event.as_str()) != Some(&rule.module.as_str()) {
            return Err(Error::conflict(crm_schemas::Reason::UnknownBusinessEvent));
        }
        if !is_in_reach(&rule.module, needs, &rule.object) {
            let needed = crm_schemas::block_of(&rule.object).to_owned();
            return Err(missing(needed, rule.labels));
        }
    }
    Ok(())
}

/// Those of a module go away with it, and those on an object with this one.
pub fn take_away(state: &mut SettingsState, whole: &Whole) {
    if let Some(rules) = state.get_mut(RULES) {
        let gone = |row: &Value| {
            let is =
                |column: &str, gone: &dyn Fn(&str) -> bool| row[column].as_str().is_some_and(gone);
            is("module", &|key| whole.is_module(key)) || is("object", &|name| whole.has(name))
        };
        rules.retain(|row| !gone(row));
    }
}
