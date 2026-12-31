//! Where the values of an action can come from, and what a tenant can set of them. A
//! place is a record that is only known when the action is done: settings never name one.
//!
//! - `record`: the one that follows the workflow, and `record.<relation>` the one that it
//!   leads to, when there can only be one.
//! - `made.<action>`: the one that an action done before made.
//! - `event.<type>`: another one that the event was about.
//!
//! A link takes the record itself, and a copy one of its fields: see [`copied`].
//!
//! [`copied`]: crate::model::copied

use std::collections::{BTreeSet, HashMap, HashSet};

use crm_guards::{Catalogue, Via};
use crm_kernel::culture::Labels;
use crm_kernel::records::{EXTENDED, Way};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, countries};
use crm_presets::Fill;
use crm_services::{Field, FieldKind as Kind, Given, Inputs, Offer};
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Reason;
use crate::model::{Action, CREATE, Definition, Maker, Spot, copied};
use crate::store::is_about;

const RECORD: &str = "record";

/// A record that is only known when the action is done.
#[derive(Debug)]
pub struct Place<'a> {
    /// Its type.
    pub object: &'a str,
    pub at: At<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum At<'a> {
    Record,
    /// The column of the record that leads there.
    Relation(&'static str),
    /// Key of the action.
    Made(&'a str),
    Event,
}

/// What a place is, whatever the spot that asks for it. `None` if it is not there.
pub fn place<'a>(
    catalogue: &'a Catalogue,
    object: &'a str,
    definition: &'a Definition,
    key: &'a str,
) -> Option<Place<'a>> {
    if key == RECORD {
        let at = At::Record;
        return Some(Place { object, at });
    }
    let (kind, rest) = key.split_once('.')?;
    match kind {
        RECORD => {
            let way = catalogue.way(object, rest).ok()?;
            let Via::Records { object, way, .. } = way.via else {
                return None;
            };
            match way {
                Way::Column(column) => Some(Place {
                    object,
                    at: At::Relation(column),
                }),
                _ => None,
            }
        }
        "made" => {
            let mut actions = definition.actions();
            let (.., action) = actions.find(|(.., action)| action.key == rest)?;
            Some(Place {
                object: action.makes()?,
                at: At::Made(rest),
            })
        }
        "event" => catalogue.record(rest).ok().map(|record| Place {
            object: record.object.name,
            at: At::Event,
        }),
        _ => None,
    }
}

/// What a record leads to, for the screens: only what leads to a single one.
#[derive(Serialize, TS)]
#[ts(export, rename = "WorkflowRelation")]
pub struct Relation {
    /// Of the place: `record.group`.
    key: String,
    labels: Labels,
    /// Type of the record that is there.
    object: &'static str,
}

pub fn relations(catalogue: &Catalogue, object: &str) -> Vec<Relation> {
    let ways = catalogue.ways(object).filter(|way| !way.archived);
    ways.filter_map(|way| match way.via {
        Via::Records {
            object,
            way: Way::Column(_),
            ..
        } => Some(Relation {
            key: format!("{RECORD}.{}", way.key),
            labels: way.labels.clone(),
            object,
        }),
        _ => None,
    })
    .collect()
}

/// The properties that a workflow uses, each with the name of its table in the schemas:
/// those that its steps show, whose change it waits for, that its actions fill in, or
/// that they read.
pub fn properties<'a>(
    catalogue: &'a Catalogue,
    object: &'a str,
    definition: &'a Definition,
) -> BTreeSet<(&'static str, &'a str)> {
    let of = |object: &str, key: &'a str| {
        let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
        let record = catalogue.record(object).ok()?;
        Some((record.object.properties.as_ref()?.target, key))
    };
    let mut used = BTreeSet::new();
    used.extend(definition.information().filter_map(|key| of(object, key)));
    for (_, _, action) in definition.actions() {
        if let Some(object) = action.object() {
            used.extend(
                action
                    .filled()
                    .into_iter()
                    .filter_map(|key| of(object, key)),
            );
        }
        for (key, field) in action.sources() {
            let way = key
                .strip_prefix(RECORD)
                .and_then(|key| key.strip_prefix('.'));
            used.extend(way.and_then(|key| of(object, key)));
            let there = place(catalogue, object, definition, key);
            used.extend(
                there
                    .zip(field)
                    .and_then(|(there, field)| of(there.object, field)),
            );
        }
    }
    used
}

/// Types of record that the actions add, change or read.
pub fn objects(definition: &Definition) -> impl Iterator<Item = &str> {
    definition.actions().flat_map(|(_, _, action)| {
        let events = action.sources();
        let events = events.filter_map(|(place, _)| place.strip_prefix("event."));
        action.object().into_iter().chain(events)
    })
}

/// Checks what a tenant sets of the actions of a workflow.
pub struct Checks<'a> {
    pub catalogue: &'a Catalogue,
    /// Type of the records that follow the workflow.
    pub object: &'a str,
    pub definition: &'a Definition,
    /// The keys that the values of each list have.
    lists: HashMap<String, HashSet<String>>,
    countries: HashSet<String>,
    creation: Offer,
    /// Those of each type of record, already asked for.
    fields: HashMap<String, Vec<Field>>,
}

impl<'a> Checks<'a> {
    pub async fn new(
        tx: &mut TenantTx,
        catalogue: &'a Catalogue,
        object: &'a str,
        definition: &'a Definition,
    ) -> Result<Self> {
        Ok(Self {
            catalogue,
            object,
            definition,
            lists: crm_schemas::value_keys(tx).await?,
            countries: countries::codes(tx).await?,
            creation: crm_services::find(tx, CREATE).await?,
            fields: HashMap::new(),
        })
    }

    /// Refuses the first thing that could never work, and says where it is.
    pub async fn all(&mut self, tx: &mut TenantTx) -> Result<()> {
        for (path, spot, action) in self.definition.actions() {
            let service = crm_services::find(tx, &action.service).await;
            let service = service.map_err(|error| error.on(format!("{path}.service")))?;
            if !service.undoable {
                let refused = Error::invalid(Reason::ActionNotUndoable);
                return Err(refused.on(format!("{path}.service")));
            }
            let fields = service.fields(tx, &action.context).await;
            let fields = fields.map_err(|error| error.within(&path))?;
            let values = format!("{path}.values");
            let on = |error: Error, key: &str| error.on(format!("{values}.{key}"));
            let known = |key: &str| fields.iter().any(|field| field.key == key);
            if let Some(key) = action.values.keys().find(|key| !known(key)) {
                return Err(on(Error::invalid(Reason::UnknownField), key));
            }
            let mut fixed = Vec::new();
            for field in &fields {
                match action.values.get(&field.key) {
                    None if field.required => {
                        return Err(on(Error::invalid(Common::Required), &field.key));
                    }
                    None => {}
                    Some(Fill::Constant { value }) => fixed.push((field, value)),
                    Some(fill) => {
                        let suits = self.suits(tx, spot, field, fill).await;
                        suits.map_err(|error| on(error, &field.key))?;
                    }
                }
            }
            self.constants(tx, action, &fixed)
                .await
                .map_err(|error| moved(error, "inputs.", &values))?;
        }
        Ok(())
    }

    /// Whether what a place has goes in this field.
    async fn suits(
        &mut self,
        tx: &mut TenantTx,
        spot: Spot<'_>,
        field: &Field,
        fill: &'a Fill,
    ) -> Result<()> {
        let unsuited = || Error::invalid(Reason::UnsuitedSource);
        let is = |yes: bool| yes.then_some(()).ok_or_else(unsuited);
        match fill {
            Fill::Constant { .. } => Ok(()),
            Fill::Date { .. } => is(field.kind == Kind::Date),
            Fill::Link { source } => {
                let object = self.place(spot, source)?;
                is(field.kind == Kind::Record && field.object.as_deref() == Some(object))
            }
            Fill::Copy { source } => {
                let (place, key) = copied(source).ok_or_else(unsuited)?;
                let object = self.place(spot, place)?;
                let there = self.fields_of(tx, object).await?.iter();
                let mut there = there.filter(|field| field.key == key);
                let there = there
                    .next()
                    .ok_or_else(|| Error::invalid(Reason::UnknownSource))?;
                is(same(field, there))
            }
        }
    }

    /// The type of the record of a place, which has to be known at this spot.
    fn place(&self, spot: Spot<'_>, key: &'a str) -> Result<&'a str> {
        let unknown = || Error::invalid(Reason::UnknownSource);
        let found = place(self.catalogue, self.object, self.definition, key);
        let found = found.ok_or_else(unknown)?;
        match found.at {
            At::Made(action) if self.definition.maker(action, spot) == Some(Maker::After) => {
                let mut actions = self.definition.actions();
                let there = actions.find(|(.., one)| one.key == action);
                let (_, there, _) = there.ok_or_else(unknown)?;
                Err(Error::invalid(Reason::MadeAfter {
                    step: there.step.labels.clone(),
                    moment: there.moment,
                    rank: there.rank + 1,
                }))
            }
            At::Event => {
                let mut events = self.definition.events_to(spot);
                let told = found.object != self.object
                    && events.any(|event| is_about(self.catalogue, event, found.object));
                told.then_some(found.object).ok_or_else(unknown)
            }
            _ => Ok(found.object),
        }
    }

    /// Those that a record of this type has, as an action would fill them in.
    async fn fields_of(&mut self, tx: &mut TenantTx, object: &str) -> Result<&[Field]> {
        if !self.fields.contains_key(object) {
            let given = Given::from([("object".to_owned(), object.to_owned())]);
            let fields = self.creation.fields(tx, &given).await?;
            self.fields.insert(object.to_owned(), fields);
        }
        Ok(&self.fields[object])
    }

    /// The values that are always the same, refused now rather than each time.
    async fn constants(
        &self,
        tx: &mut TenantTx,
        action: &Action,
        fixed: &[(&Field, &Value)],
    ) -> Result<()> {
        let on = |reason: Reason, key: &str| Error::invalid(reason).on(format!("inputs.{key}"));
        for (field, _) in fixed {
            match field.kind {
                Kind::Record | Kind::Member => {
                    return Err(on(Reason::NoFixedRecord, &field.key));
                }
                Kind::Group => return Err(on(Reason::UnsuitedSource, &field.key)),
                _ => {}
            }
        }
        let fields: Vec<Field> = fixed.iter().map(|(field, _)| (*field).clone()).collect();
        let norms: Vec<String> = fields.iter().filter_map(|one| one.norm.clone()).collect();
        let norms = crm_schemas::norms(tx, &norms).await?;
        let values = fixed.iter();
        let values: Inputs = values
            .map(|(field, value)| (field.key.clone(), (*value).clone()))
            .collect();
        let values = crm_services::check(&fields, &norms, &values)?;
        for (field, _) in fixed {
            let known = match (field.kind, &field.list) {
                (Kind::Country, _) => &self.countries,
                (Kind::List, Some(list)) => match self.lists.get(list) {
                    Some(keys) => keys,
                    None => continue,
                },
                _ => continue,
            };
            let value = values.get(&field.key);
            let all = match value {
                Some(Value::Array(items)) => items.as_slice(),
                value => value.map(std::slice::from_ref).unwrap_or_default(),
            };
            let mut all = all.iter().filter_map(Value::as_str);
            if all.any(|value| !known.contains(value)) {
                let refused = Error::invalid(crm_schemas::Reason::UnknownValue);
                return Err(refused.on(format!("inputs.{}", field.key)));
            }
        }
        self.limits(tx, action, &values).await
    }

    /// The properties also have limits, that their schema knows.
    async fn limits(&self, tx: &mut TenantTx, action: &Action, values: &Inputs) -> Result<()> {
        let record = action
            .object()
            .and_then(|name| self.catalogue.record(name).ok());
        let Some(record) = record else {
            return Ok(());
        };
        let property = |key: &str| Some(key.strip_prefix(EXTENDED)?.strip_prefix('.')?.to_owned());
        let extended: Map<String, Value> = match (action.makes(), action.filled().first()) {
            (None, Some(field)) => {
                let value = property(field).zip(values.get("value").cloned());
                value.into_iter().collect()
            }
            _ => {
                let values = values.iter();
                values
                    .filter_map(|(key, value)| Some((property(key)?, value.clone())))
                    .collect()
            }
        };
        if let Some(definition) = crm_schemas::definition_of(tx, record).await? {
            let checked = definition.validate_some(&extended, &Map::new());
            checked.map_err(|error| match action.makes() {
                Some(_) => error.within("inputs"),
                None => error.on("inputs.value"),
            })?;
        }
        Ok(())
    }
}

/// Whether a field can have what the other one holds.
fn same(field: &Field, there: &Field) -> bool {
    let choices = |field: &Field| -> Vec<String> {
        field
            .choices
            .iter()
            .map(|choice| choice.key.clone())
            .collect()
    };
    field.kind != Kind::Group
        && field.kind == there.kind
        && field.multiple == there.multiple
        && field.list == there.list
        && field.object == there.object
        && choices(field) == choices(there)
}

/// An error about `from…`, told under this path.
fn moved(error: Error, from: &str, path: &str) -> Error {
    match error.field().and_then(|field| field.strip_prefix(from)) {
        Some(rest) => {
            let field = format!("{path}.{rest}");
            error.on(field)
        }
        None => error,
    }
}
