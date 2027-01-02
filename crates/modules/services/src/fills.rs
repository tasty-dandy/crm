//! The tables whose new rows start with what a service finds. Like the presets, it
//! only fills in what people see and can still change: whatever is saved is checked as
//! usual, whoever it comes from.

use std::collections::{HashMap, HashSet};

use crm_kernel::culture::Labels;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Error, Reason as Common, Result, SettingsState, TenantTx, events};
use crm_presets::fillable::{self, Fillable, Kind};
use crm_schemas::{Field, FieldType, Table};
use serde_json::{Map, Value};
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{
    Definition, FillInput, FillView, Filled, Found, Proposal, Service, ServiceFill,
};
use crate::{FILL, FILLS, Reason, SERVICE, objects, store};

/// In front of the key of a property.
const EXTENDED: &str = "extended.";
/// Kind of a property among what others use.
const PROPERTY: &str = "schema.field";

/// Not those of what is archived, be it the table or the service.
async fn all(tx: &mut TenantTx) -> Result<Vec<ServiceFill>> {
    Ok(sqlx::query_as(
        "SELECT id, target, service, fields FROM services.fills
         WHERE NOT schemas.is_archived(target) AND NOT schemas.is_archived(service)
         ORDER BY target",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// For everyone: the screens that add something need them.
pub async fn views(tx: &mut TenantTx) -> Result<Vec<FillView>> {
    let services: HashMap<_, _> = store::all(tx)
        .await?
        .into_iter()
        .map(|s| (s.name(), s))
        .collect();
    let view = |fill: ServiceFill| {
        let service = services.get(&fill.service)?;
        Some(FillView {
            labels: service.labels.clone(),
            input: service.definition.inputs.first()?.labels.clone(),
            fill,
        })
    };
    Ok(all(tx).await?.into_iter().filter_map(view).collect())
}

async fn find(tx: &mut TenantTx, target: &str) -> Result<ServiceFill> {
    let mut all = all(tx).await?.into_iter();
    all.find(|fill| fill.target == target)
        .ok_or(Error::NotFound)
}

/// Whether what a service gives can go in a property.
fn takes(field: &Field) -> bool {
    let is_simple = !matches!(
        field.field_type,
        FieldType::Link | FieldType::File | FieldType::Object
    );
    is_simple && !field.is_calculated()
}

pub async fn save(
    tx: &mut TenantTx,
    tables: &'static [Table],
    target: &str,
    input: FillInput,
) -> Result<()> {
    uses::lock(tx).await?;
    let tables = &crm_schemas::tables(tx, tables).await?;
    let known = fillable::find(&tx.records().await?, tables, target);
    let known = known.ok_or_else(|| Error::invalid(Reason::UnknownFillTarget).on("target"))?;
    let service = store::named(tx, &input.service).await?;
    let service = service.ok_or_else(|| Error::invalid(Reason::UnknownService).on("service"))?;
    if !service.definition.suits_a_table() {
        return Err(Error::invalid(Reason::ServiceUnsuited).on("service"));
    }
    store::check_reach(tx, target, &input.service).await?;
    if input.fields.is_empty() {
        return Err(Error::invalid(Common::Required).on("fields"));
    }
    let properties = known.table.definition(tx).await?;
    let properties: Vec<&Field> = properties.iter().flat_map(|d| d.active_fields()).collect();
    let mut filled = HashSet::new();
    for Filled { output, field } in &input.fields {
        let on = |error: Error| error.on(format!("fields.{field}"));
        if !service.definition.gives.contains(output) {
            let key = output.clone();
            return Err(on(Error::invalid(Reason::UnknownOutput { key })));
        }
        let there = match field.strip_prefix(EXTENDED) {
            Some(key) => properties.iter().any(|one| one.key == key && takes(one)),
            None => known.field(field).is_some(),
        };
        if !there {
            return Err(on(Error::invalid(crm_schemas::Reason::UnknownProperty)));
        }
        if !filled.insert(field) {
            return Err(on(Error::invalid(Reason::FieldFilledTwice)));
        }
    }
    let (id, new): (Uuid, bool) = sqlx::query_as(
        "INSERT INTO services.fills (id, target, service, fields) VALUES ($1, $2, $3, $4)
         ON CONFLICT (target) DO UPDATE
             SET service = EXCLUDED.service, fields = EXCLUDED.fields
         RETURNING id, id = $1",
    )
    .bind(Uuid::now_v7())
    .bind(target)
    .bind(&input.service)
    .bind(Json(&input.fields))
    .fetch_one(tx.conn())
    .await?;
    let event = if new {
        objects::FILL_CREATED
    } else {
        objects::FILL_UPDATED
    };
    events::record(tx, event, id).await
}

pub async fn delete(tx: &mut TenantTx, target: &str) -> Result<()> {
    let fill = find(tx, target).await?;
    sqlx::query("DELETE FROM services.fills WHERE id = $1")
        .bind(fill.id)
        .execute(tx.conn())
        .await?;
    events::record(tx, objects::FILL_DELETED, fill.id).await
}

/// What a person who may add rows to this table searches with.
pub async fn usable(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &'static [Table],
    target: &str,
) -> Result<(ServiceFill, Service)> {
    let fill = find(tx, target).await?;
    let tables = crm_schemas::tables(tx, tables).await?;
    let table = tables.into_iter().find(|table| table.target == target);
    let table = table.ok_or(Error::NotFound)?;
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|record| record.object.table == table.object);
    let write = record.and_then(|record| record.write);
    ctx.require(write.ok_or(Error::NotFound)?)?;
    let service = store::named(tx, &fill.service).await?;
    Ok((fill, service.ok_or(Error::NotFound)?))
}

/// What was found, as the fields of the table take it.
pub async fn proposals(
    tx: &mut TenantTx,
    tables: &'static [Table],
    fill: &ServiceFill,
    found: Vec<Found>,
) -> Result<Vec<Proposal>> {
    let tables = &crm_schemas::tables(tx, tables).await?;
    let target = fillable::find(&tx.records().await?, tables, &fill.target);
    let target = target.ok_or(Error::NotFound)?;
    let definition = target.table.definition(tx).await?;
    let mut proposals = Vec::new();
    for values in found {
        let mut one = Proposal {
            title: String::new(),
            fields: Map::new(),
            extended: Map::new(),
        };
        let mut title: Vec<&str> = Vec::new();
        for Filled { output, field } in &fill.fields.0 {
            let Some(raw) = values.get(output) else {
                continue;
            };
            if !title.contains(&raw.as_str()) {
                title.push(raw);
            }
            if let Some(key) = field.strip_prefix(EXTENDED) {
                let mut active = definition.iter().flat_map(|d| d.active_fields());
                let Some(field) = active.find(|one| one.key == key && takes(one)) else {
                    continue;
                };
                let Some(value) = of_property(tx, field, raw).await? else {
                    continue;
                };
                let alone = Map::from_iter([(key.to_owned(), value.clone())]);
                let checked = definition
                    .as_ref()
                    .map(|d| d.validate_some(&alone, &Map::new()));
                // A text that no norm accepts is shown all the same: whoever saves it is
                // told what is wrong, and corrects it.
                if checked.is_some_and(|checked| checked.is_ok())
                    || field.field_type == FieldType::Text
                {
                    one.extended.insert(key.to_owned(), value);
                }
            } else if let Some(field) = target.field(field)
                && let Some(value) = of_column(tx, field, raw).await?
            {
                one.fields.insert(field.key.to_owned(), value);
            }
        }
        if !one.fields.is_empty() || !one.extended.is_empty() {
            one.title = title.join(", ");
            proposals.push(one);
        }
    }
    Ok(proposals)
}

fn number(raw: &str) -> Option<Value> {
    serde_json::from_str::<serde_json::Number>(raw)
        .ok()
        .map(Value::Number)
}

fn boolean(raw: &str) -> Option<Value> {
    match raw {
        "true" | "1" => Some(true.into()),
        "false" | "0" => Some(false.into()),
        _ => None,
    }
}

fn is_named(labels: &Labels, raw: &str) -> bool {
    let mut names = labels.iter();
    names.any(|(_, name)| name.to_lowercase() == raw.to_lowercase())
}

/// The value of a list with this key, or this name in any language.
async fn listed(tx: &mut TenantTx, list: &str, raw: &str) -> Result<Option<Value>> {
    let values = crm_schemas::listed(tx, list).await?;
    let mut values = values.into_iter().filter(|value| !value.archived);
    let found = values.find(|value| {
        value.key.to_lowercase() == raw.to_lowercase() || is_named(&value.labels, raw)
    });
    Ok(found.map(|value| value.key.into()))
}

async fn of_column(tx: &mut TenantTx, field: &Fillable, raw: &str) -> Result<Option<Value>> {
    let value = match field.kind {
        Kind::Text | Kind::Date => Some(raw.into()),
        Kind::Number => number(raw),
        Kind::Boolean => boolean(raw),
        Kind::Country => Some(raw.to_uppercase().into()),
        Kind::List => listed(tx, field.list.unwrap_or_default(), raw).await?,
        // No column of the program has any.
        Kind::Person | Kind::Team => None,
        Kind::Choice => {
            let mut choices = field.choices.iter();
            let choice = choices.find(|choice| {
                choice.key == raw.to_lowercase() || is_named(&choice.names.into(), raw)
            });
            choice.map(|choice| choice.key.into())
        }
    };
    let Some(value) = value else {
        return Ok(None);
    };
    match field.check(tx, &value).await {
        Ok(checked) => Ok(checked),
        Err(Error::Invalid(_)) if field.kind == Kind::Text => Ok(Some(value)),
        Err(Error::Invalid(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn of_property(tx: &mut TenantTx, field: &Field, raw: &str) -> Result<Option<Value>> {
    let value = match field.field_type {
        FieldType::Text | FieldType::Date => Some(raw.into()),
        FieldType::Number => number(raw),
        FieldType::Boolean => boolean(raw),
        FieldType::List => match &field.list {
            Some(list) => listed(tx, list, raw).await?,
            None => None,
        },
        FieldType::Link | FieldType::File | FieldType::Object => None,
    };
    Ok(value.map(|value| match field.multiple {
        true => Value::Array(vec![value]),
        false => value,
    }))
}

fn suits(fill: &ServiceFill, definition: &Definition) -> bool {
    let mut fields = fill.fields.iter();
    definition.suits_a_table() && fields.all(|one| definition.gives.contains(&one.output))
}

async fn usages(
    tx: &mut TenantTx,
    tables: &'static [Table],
    fills: Vec<ServiceFill>,
) -> Result<Vec<Usage>> {
    if fills.is_empty() {
        return Ok(Vec::new());
    }
    let tables = crm_schemas::tables(tx, tables).await?;
    let usage = |fill: ServiceFill| {
        let table = tables.iter().find(|table| table.target == fill.target);
        Usage {
            object: FILL,
            id: fill.id,
            labels: table.map(|table| table.names.into()).unwrap_or_default(),
        }
    };
    Ok(fills.into_iter().map(usage).collect())
}

/// The tables that a service would not fill any more if it became this.
pub async fn unsuited(
    tx: &mut TenantTx,
    tables: &'static [Table],
    service: &str,
    definition: &Definition,
) -> Result<Vec<Usage>> {
    let mut fills = all(tx).await?;
    fills.retain(|fill| fill.service == service && !suits(fill, definition));
    usages(tx, tables, fills).await
}

pub async fn relying_on(
    tx: &mut TenantTx,
    tables: &'static [Table],
    setting: &Setting<'_>,
) -> Result<Vec<Usage>> {
    if !matches!(setting.kind, PROPERTY | SERVICE | MODULE) {
        return Ok(Vec::new());
    }
    let mut fills = all(tx).await?;
    let service = crate::name_of(setting.within, setting.key);
    fills.retain(|fill| match setting.kind {
        SERVICE => fill.service == service,
        MODULE => store::relies(&fill.target, &fill.service, setting),
        _ => {
            let key = |one: &Filled| one.field.strip_prefix(EXTENDED) == Some(setting.key);
            fill.target == setting.within && fill.fields.iter().any(key)
        }
    });
    usages(tx, tables, fills).await
}

/// Those that lost their service, or their table.
pub async fn unsound(tx: &mut TenantTx, tables: &'static [Table]) -> Result<Vec<Usage>> {
    let mut fills = all(tx).await?;
    if fills.is_empty() {
        return Ok(Vec::new());
    }
    let services = store::all(tx).await?;
    let known = crm_schemas::tables(tx, tables).await?;
    fills.retain(|fill| {
        let service = services
            .iter()
            .find(|service| service.name() == fill.service);
        !service.is_some_and(|service| suits(fill, &service.definition))
            || !known.iter().any(|table| table.target == fill.target)
    });
    usages(tx, tables, fills).await
}

fn kept(settings: &SettingsState) -> Result<Vec<ServiceFill>> {
    let rows = settings.get(FILLS).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// The module of each one: that of its table or, on those of the base one, that of its
/// service.
pub fn in_modules(settings: &SettingsState) -> HashMap<String, String> {
    let services = crm_schemas::rows_in_modules(settings, FILLS, "service");
    let mut modules = services;
    modules.extend(crm_schemas::rows_in_modules(settings, FILLS, "target"));
    modules
}

pub fn check_settings(settings: &SettingsState) -> Result<()> {
    let fills = kept(settings)?;
    if fills.is_empty() {
        return Ok(());
    }
    let services = store::kept(settings)?;
    let needs = crm_schemas::needs_in(settings)?;
    for fill in fills {
        let service = services
            .iter()
            .find(|service| service.name() == fill.service);
        let service = service.ok_or_else(|| Error::invalid(Reason::UnknownService))?;
        if !suits(&fill, &service.definition) {
            return Err(Error::invalid(Reason::ServiceUnsuited));
        }
        if let Some((by, module)) = crm_schemas::link(&fill.target, &fill.service) {
            let needed = needs.get(by).map(Vec::as_slice).unwrap_or_default();
            if !needed.iter().any(|key| key == module) {
                return Err(store::out_of_reach(by, module));
            }
        }
    }
    Ok(())
}
