//! The tables whose new rows start with what a service finds. Like the presets, it
//! only fills in what people see and can still change: whatever is saved is checked as
//! usual, whoever it comes from.

use std::collections::{HashMap, HashSet};

use crm_kernel::culture::Labels;
use crm_kernel::services::Caller;
use crm_kernel::structure::MODULE;
use crm_kernel::uses::{self, Setting, Usage};
use crm_kernel::{Context, Db, Error, Reason as Common, Result, SettingsState, TenantTx, events};
use crm_presets::fillable::{self, Fillable, Kind};
use crm_schemas::{Field, FieldType, Table};
use serde_json::{Map, Value};
use sqlx::types::Json;
use uuid::Uuid;

use crate::call::{self, Inputs};
use crate::model::{
    Definition, FillInput, FillView, Filled, Found, Proposal, Service, ServiceFill,
};
use crate::rust::{self, RustService};
use crate::{FILL, FILLS, Reason, SERVICE, addresses, objects, store};

/// In front of the key of a property.
const EXTENDED: &str = "extended.";
/// Kind of a property among what others use.
const PROPERTY: &str = "schema.field";

/// What can fill a table: the service of the CRM that finds addresses, or one of a module.
#[derive(Clone, Debug)]
pub enum Filler {
    Addresses,
    Outside(Box<Service>),
    Rust(Box<RustService>),
}

/// Those that the modules propose.
struct Own {
    outside: Vec<Service>,
    rust: Vec<RustService>,
}

impl Own {
    async fn all(tx: &mut TenantTx) -> Result<Self> {
        Ok(Self {
            outside: store::all(tx).await?,
            rust: rust::store::all(tx).await?,
        })
    }
}

impl Filler {
    /// The one with this full name among `services`.
    fn among(services: &Own, name: &str) -> Option<Self> {
        if name == addresses::name() {
            return Some(Self::Addresses);
        }
        if rust::is_rust(name) {
            let service = services.rust.iter().find(|one| one.name() == name)?;
            return Some(Self::Rust(Box::new(service.clone())));
        }
        let service = services.outside.iter().find(|one| one.name() == name)?;
        Some(Self::Outside(Box::new(service.clone())))
    }

    async fn named(tx: &mut TenantTx, name: &str) -> Result<Option<Self>> {
        if name == addresses::name() {
            return Ok(Some(Self::Addresses));
        }
        if rust::is_rust(name) {
            let service = rust::store::named(tx, name).await?;
            return Ok(service.map(|service| Self::Rust(Box::new(service))));
        }
        let service = store::named(tx, name).await?;
        Ok(service.map(|service| Self::Outside(Box::new(service))))
    }

    fn suits_a_table(&self) -> bool {
        match self {
            Self::Addresses => true,
            Self::Outside(service) => service.definition.suits_a_table(),
            Self::Rust(service) => service.definition.content.typed().is_some(),
        }
    }

    fn gives(&self, output: &str) -> bool {
        match self {
            Self::Addresses => addresses::GIVES.contains(&output),
            Self::Outside(service) => service.definition.gives.iter().any(|one| one == output),
            Self::Rust(service) => service.definition.content.gives(output),
        }
    }

    fn suits(&self, fill: &ServiceFill) -> bool {
        self.suits_a_table() && fill.fields.iter().all(|one| self.gives(&one.output))
    }

    fn view(self, fill: ServiceFill) -> Option<FillView> {
        Some(match self {
            Self::Addresses => FillView {
                fill,
                labels: addresses::NAMES.into(),
                input: addresses::INPUT.into(),
                countries: addresses::COUNTRIES.map(str::to_owned).to_vec(),
            },
            Self::Outside(service) => FillView {
                fill,
                input: service.definition.inputs.first()?.labels.clone(),
                labels: service.labels,
                countries: Vec::new(),
            },
            Self::Rust(service) => FillView {
                fill,
                input: service.definition.content.typed()?.labels.clone(),
                labels: service.labels,
                countries: Vec::new(),
            },
        })
    }

    /// Whoever asks has no transaction open.
    pub async fn search(
        &self,
        db: &Db,
        caller: &Caller,
        ctx: &Context,
        text: &str,
    ) -> Result<Vec<Found>> {
        let service = match self {
            Self::Addresses => return Ok(addresses::search(caller, ctx, text).await?),
            Self::Outside(service) => service,
            Self::Rust(service) => {
                let input = service.definition.content.typed().ok_or(Error::NotFound)?;
                let inputs = Inputs::from_iter([(input.key.clone(), text.trim().into())]);
                return Ok(vec![
                    rust::computed(db, ctx, &service.definition, &inputs).await?,
                ]);
            }
        };
        let input = service.definition.inputs.first().ok_or(Error::NotFound)?;
        let inputs = Inputs::from_iter([(input.key.clone(), text.trim().into())]);
        call::call(db, caller, ctx, service, &inputs).await
    }
}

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
    let services = Own::all(tx).await?;
    let view = |fill: ServiceFill| Filler::among(&services, &fill.service)?.view(fill);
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
    let service = Filler::named(tx, &input.service).await?;
    let service = service.ok_or_else(|| Error::invalid(Reason::UnknownService).on("service"))?;
    if !service.suits_a_table() {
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
        if !service.gives(output) {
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
) -> Result<(ServiceFill, Filler)> {
    let fill = find(tx, target).await?;
    let tables = crm_schemas::tables(tx, tables).await?;
    let table = tables.into_iter().find(|table| table.target == target);
    let table = table.ok_or(Error::NotFound)?;
    let records = tx.records().await?;
    let mut records = records.iter();
    let record = records.find(|record| record.object.table == table.object);
    let write = record.and_then(|record| record.write);
    ctx.require(write.ok_or(Error::NotFound)?)?;
    let service = Filler::named(tx, &fill.service).await?;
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
            // Whether it exists and where it is do not tell it from the others.
            let is_found = target.field(field).is_some_and(|field| field.found);
            if !is_found && !title.contains(&raw.as_str()) {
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
            // A service that does not say whether it is sure found it all the same.
            for field in &target.fields {
                let is_told = fill.fields.iter().any(|one| one.field == field.key);
                if field.found && field.kind == Kind::Boolean && !is_told {
                    one.fields.insert(field.key.to_owned(), true.into());
                }
            }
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
    let kinds = [
        PROPERTY,
        SERVICE,
        MODULE,
        rust::RUST,
        rust::INPUT,
        rust::OUTPUT,
    ];
    if !kinds.contains(&setting.kind) {
        return Ok(Vec::new());
    }
    let mut fills = all(tx).await?;
    let service = crate::name_of(setting.within, setting.key);
    let in_rust = rust::name_of(setting.within, setting.key);
    let typed = match setting.kind {
        rust::INPUT => rust::store::named(tx, setting.within).await?,
        _ => None,
    };
    let typed = typed
        .as_ref()
        .and_then(|one| one.definition.content.typed());
    let is_typed = typed.is_some_and(|one| one.key == setting.key);
    fills.retain(|fill| match setting.kind {
        rust::RUST => fill.service == in_rust,
        rust::INPUT => is_typed && fill.service == setting.within,
        rust::OUTPUT => {
            let mut fields = fill.fields.iter();
            fill.service == setting.within && fields.any(|one| one.output == setting.key)
        }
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
    let services = Own::all(tx).await?;
    let known = crm_schemas::tables(tx, tables).await?;
    fills.retain(|fill| {
        let service = Filler::among(&services, &fill.service);
        !service.is_some_and(|service| service.suits(fill))
            || !known.iter().any(|table| table.target == fill.target)
    });
    usages(tx, tables, fills).await
}

fn kept(settings: &SettingsState) -> Result<Vec<ServiceFill>> {
    let rows = settings.get(FILLS).cloned().unwrap_or_default();
    Ok(serde_json::from_value(Value::Array(rows))?)
}

/// What the migration gave to every tenant: a version from before it says nothing of it.
/// Since then, one without it does not want it.
pub fn complete(settings: &mut SettingsState, from: i64) {
    let fills = settings.entry(FILLS.to_owned()).or_default();
    let has_one = fills.iter().any(|row| row["target"] == addresses::TABLE);
    if from < addresses::SINCE && !has_one {
        fills.push(addresses::fill());
    }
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
    let services = Own {
        outside: store::kept(settings)?,
        rust: rust::store::kept(settings)?,
    };
    let needs = crm_schemas::needs_in(settings)?;
    for fill in fills {
        let service = Filler::among(&services, &fill.service);
        let service = service.ok_or_else(|| Error::invalid(Reason::UnknownService))?;
        if !service.suits(&fill) {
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_version_from_before_the_addresses_has_their_service() {
        let completed = |fills: Value, from: i64| {
            let rows = fills.as_array().unwrap().clone();
            let mut settings = SettingsState::from([(FILLS.to_owned(), rows)]);
            complete(&mut settings, from);
            json!(settings[FILLS])
        };
        assert_eq!(completed(json!([]), 5), json!([addresses::fill()]));
        let own = json!([{ "target": addresses::TABLE, "service": "m_postal:find" }]);
        assert_eq!(completed(own.clone(), 5), own);
        // Since then, nobody wants it where it is not.
        assert_eq!(completed(json!([]), addresses::SINCE), json!([]));
    }
}
