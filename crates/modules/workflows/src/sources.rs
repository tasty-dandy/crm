//! Where the values of an action can come from, and what a tenant can set of them. A
//! place is a record that is only known when the action is done: settings never name one.
//!
//! - `record`: the one that follows the workflow, and `record.<relation>` the one that it
//!   leads to, when there can only be one.
//! - `made.<action>`: the one that an action done before made.
//! - `result.<action>`: what the service written in Rust that an action called before gave:
//!   see [`results`].
//! - `event.<type>`: another one that the event was about.
//! - `origin.<type>`: the one that the event of the tenant that started the workflow was
//!   sent from, if it is of this type.
//! - `started.<event>`: this event itself, which has fields as a record does.
//! - `arrived.<event>`: the event of the tenant that has the record enter or leave the step,
//!   if it is this one.
//!
//! - `person`: no record, but whoever makes the passage: see [`person`].
//!
//! A link takes the record itself, and a copy one of its fields: see [`copied`]. A hole in
//! a text reads one too, or something of the step: `step.name`.
//!
//! [`copied`]: crate::model::copied
//! [`person`]: crate::person
//! [`results`]: crate::results

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crm_filling::copies;
use crm_guards::{Catalogue, Kind as Information, Via};
use crm_kernel::culture::Labels;
use crm_kernel::records::{EXTENDED, Way};
use crm_kernel::{Error, Reason as Common, Result, TenantTx, countries, text};
use crm_presets::{Fill, Fills, Hole, Part};
use crm_services::{Field, FieldKind as Kind, Given, Inputs, Offer};
use crm_transactions::{LinkedTable, row_field};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::Reason;
use crate::composing::{self, Origin, StepFact};
use crate::model::{Action, CREATE, Definition, Maker, Moment, Spot, copied};
use crate::person::{self, PERSON};
use crate::results::{self, RESULT};
use crate::sending;
use crate::store::{changing, is_about};
use crate::turns;
use crate::wrongs::Wrongs;

pub const RECORD: &str = "record";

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
    /// Key of the action. No record either: its type is the full name of the service.
    Result(&'a str),
    Event,
    /// With its type.
    Origin(&'a str),
    /// Key of the event. No record is there: only its fields can be read.
    Started(&'a str),
    /// The same, for the one that has the record enter or leave the step.
    Arrived(&'a str),
    /// Whoever makes the passage. No record either.
    Person,
}

impl At<'_> {
    /// Whether a record is there, that a link can lead to.
    pub fn is_record(&self) -> bool {
        !matches!(
            self,
            Self::Result(_) | Self::Started(_) | Self::Arrived(_) | Self::Person
        )
    }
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
    if key == PERSON {
        let at = At::Person;
        return Some(Place { object: PERSON, at });
    }
    let (kind, rest) = key.split_once('.')?;
    match kind {
        RECORD => {
            let (object, column) = relation(catalogue, object, rest)?;
            let at = At::Relation(column);
            Some(Place { object, at })
        }
        "made" => {
            let mut actions = definition.actions();
            let (.., action) = actions.find(|(.., action)| action.key == rest)?;
            Some(Place {
                object: action.makes()?,
                at: At::Made(rest),
            })
        }
        "result" => {
            let mut actions = definition.actions();
            let (.., action) = actions.find(|(.., action)| action.key == rest)?;
            action.computes().then_some(Place {
                object: &action.service,
                at: At::Result(rest),
            })
        }
        "event" => catalogue.record(rest).ok().map(|record| Place {
            object: record.object.name,
            at: At::Event,
        }),
        "origin" => {
            let mut starts = definition.starts.iter();
            let object = starts.find_map(|start| Some(start.follows.get_key_value(rest)?.0))?;
            Some(Place {
                object,
                at: At::Origin(object),
            })
        }
        "started" => {
            let mut starts = definition.starts.iter();
            starts.find(|start| crm_schemas::key_of(&start.event) == Some(rest))?;
            Some(Place {
                object: catalogue.event(rest)?.target,
                at: At::Started(rest),
            })
        }
        "arrived" => {
            let mut ways = definition.steps.iter().flat_map(|step| &step.transitions);
            ways.find(|way| way.event.as_deref().and_then(crm_schemas::key_of) == Some(rest))?;
            Some(Place {
                object: catalogue.event(rest)?.target,
                at: At::Arrived(rest),
            })
        }
        _ => None,
    }
}

/// The type of the single record that a relation leads to, and the column that does.
fn relation(
    catalogue: &Catalogue,
    object: &str,
    key: &str,
) -> Option<(&'static str, &'static str)> {
    match catalogue.way(object, key).ok()?.via {
        Via::Records {
            object,
            way: Way::Column(column),
            ..
        } => Some((object, column)),
        _ => None,
    }
}

/// The type of the records of a place that is known without any action: the record
/// itself, or what it leads to by this column.
pub fn followed<'a>(
    catalogue: &Catalogue,
    object: &'a str,
    place: &str,
) -> Option<(&'a str, Option<&'static str>)> {
    if place == RECORD {
        return Some((object, None));
    }
    let key = place.strip_prefix(RECORD)?.strip_prefix('.')?;
    let (object, column) = relation(catalogue, object, key)?;
    Some((object, Some(column)))
}

/// The fields of a type of record that no two of them can have the same of, and that an
/// event can hold: the database itself refuses it, whatever made it do so.
pub async fn single<'a>(
    tx: &mut TenantTx,
    catalogue: &'a Catalogue,
    object: &str,
) -> Result<Vec<&'a crm_guards::Information>> {
    let record = catalogue.record(object).map_err(Error::invalid)?;
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT a.attname::text FROM pg_index i
             JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = i.indkey[0]
         WHERE i.indrelid = to_regclass($1) AND i.indisunique AND i.indisvalid
             AND i.indnkeyatts = 1 AND i.indpred IS NULL",
    )
    .bind(record.object.table)
    .fetch_all(tx.conn())
    .await?;
    let all = catalogue.all_of(object).iter();
    let single = all.filter(|one| {
        let told = column_of(one).is_some_and(|column| columns.iter().any(|one| one == column));
        told && !one.archived
    });
    Ok(single.collect())
}

/// The column of a field that an event can find a record by.
pub fn column_of(field: &crm_guards::Information) -> Option<&str> {
    match &field.place {
        crm_guards::Place::Column(column)
            if matches!(field.kind, Information::Text | Information::Number) && !field.of_link =>
        {
            Some(column)
        }
        _ => None,
    }
}

/// One of them, for the screens.
#[derive(Serialize, TS)]
#[ts(export, rename = "WorkflowSingle")]
pub struct Single {
    key: String,
    labels: Labels,
    kind: Information,
}

impl From<&crm_guards::Information> for Single {
    fn from(one: &crm_guards::Information) -> Self {
        Self {
            key: one.key.clone(),
            labels: one.labels.clone(),
            kind: one.kind,
        }
    }
}

/// The information that a place has with this key, of a record or of an event. Not of a
/// result: see [`results::information`].
pub fn information<'a>(
    catalogue: &'a Catalogue,
    place: &Place<'_>,
    key: &str,
) -> Option<&'a crm_guards::Information> {
    match place.at {
        // Nothing changes there: every field can be read.
        At::Started(_) | At::Arrived(_) => {
            crm_guards::find(catalogue.all_of(place.object), key).ok()
        }
        At::Person => person::information(key),
        At::Result(_) => None,
        _ => changing(catalogue, place.object, key),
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
/// those that its steps show, whose change it waits for, that it adds up, that its
/// actions fill in, or that they read.
pub fn properties<'a>(
    catalogue: &'a Catalogue,
    object: &'a str,
    definition: &'a Definition,
) -> BTreeSet<(&'a str, &'a str)> {
    let of = |object: &str, key: &'a str| copies::property(catalogue, object, key);
    let mut used: BTreeSet<(&'a str, &'a str)> = BTreeSet::new();
    used.extend(definition.information().filter_map(|key| of(object, key)));
    for (_, button) in definition.buttons() {
        for (_, hole) in crm_filling::texts::holes_of(&button.question) {
            let read = copies::properties(catalogue, object, &hole.source);
            used.extend(read);
        }
    }
    used.extend(definition.records().filter_map(|(_, records)| {
        let total = records.total.as_ref()?;
        of(&records.object, &total.field)
    }));
    for (_, _, action) in definition.actions() {
        if let Some(object) = action.object() {
            used.extend(
                action
                    .filled()
                    .into_iter()
                    .filter_map(|key| of(object, key)),
            );
            let record = catalogue.record(object).ok();
            used.extend(action.filled().into_iter().filter_map(|key| {
                let (table, field) = row_field(key)?;
                let mut parts = record?.object.parts.iter();
                let part = parts.find(|part| part.field == table)?;
                Some((
                    part.properties.as_ref()?.target,
                    crm_schemas::property_key(field)?,
                ))
            }));
        }
        // The fields of the event that it sends.
        let given = action.values.keys().filter_map(|key| {
            let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
            Some((action.sends()?, key))
        });
        used.extend(given);
        for (key, field) in action.sources() {
            let way = key
                .strip_prefix(RECORD)
                .and_then(|key| key.strip_prefix('.'));
            used.extend(way.and_then(|key| of(object, key)));
            let there = place(catalogue, object, definition, key);
            used.extend(there.zip(field).and_then(|(there, field)| match there.at {
                At::Started(event) | At::Arrived(event) => {
                    let event = catalogue.event(event)?;
                    let key = field.strip_prefix(EXTENDED)?.strip_prefix('.')?;
                    Some((event.target, key))
                }
                At::Result(_) => None,
                _ => of(there.object, field),
            }));
        }
    }
    for one in definition.awaited() {
        for (from, place) in one.follows {
            let way = place.strip_prefix(RECORD);
            let way = way.and_then(|key| key.strip_prefix('.'));
            used.extend(way.and_then(|key| of(from, key)));
        }
        let change = one.source().zip(one.change);
        used.extend(change.and_then(|(from, change)| of(from, &change.field)));
        if let Some(both) = one.matches {
            used.extend(of(object, &both.to));
            let event = crm_schemas::key_of(one.event).and_then(|key| catalogue.event(key));
            let field = both.field.strip_prefix(EXTENDED);
            let field = field.and_then(|key| key.strip_prefix('.'));
            used.extend(event.map(|event| event.target).zip(field));
        }
    }
    used
}

/// Types of record that the actions add, change or read, those that a transition waits
/// for, and those that an event can be sent from.
pub fn objects(definition: &Definition) -> impl Iterator<Item = &str> {
    let expected = definition.records().map(|(_, one)| one.object.as_str());
    let of_actions = definition.actions().flat_map(|(_, _, action)| {
        let events = action.sources();
        let events = events.filter_map(|(place, _)| place.strip_prefix("event."));
        action.object().into_iter().chain(events)
    });
    let origins = definition.awaited().flat_map(|one| one.follows.keys());
    of_actions
        .chain(expected)
        .chain(origins.map(String::as_str))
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
    /// What each service written in Rust that it calls gives, by full name.
    results: HashMap<String, Vec<Field>>,
}

impl<'a> Checks<'a> {
    pub async fn new(
        tx: &mut TenantTx,
        catalogue: &'a Catalogue,
        object: &'a str,
        definition: &'a Definition,
    ) -> Result<Self> {
        let mut results = HashMap::new();
        for (.., action) in definition.actions().filter(|(.., one)| one.computes()) {
            if let Some(service) = crm_services::rust_named(tx, &action.service).await? {
                let given = service.definition.content.results();
                results.insert(action.service.clone(), given);
            }
        }
        Ok(Self {
            catalogue,
            object,
            definition,
            lists: crm_schemas::value_keys(tx).await?,
            countries: countries::codes(tx).await?,
            creation: crm_services::find(tx, CREATE).await?,
            fields: HashMap::new(),
            results,
        })
    }

    /// The places that are known at this spot, by key.
    fn places(&self, spot: Spot<'_>) -> Vec<String> {
        let mut all = vec![RECORD.to_owned()];
        let relations = relations(self.catalogue, self.object).into_iter();
        all.extend(relations.map(|one| one.key));
        let made = self.definition.actions().filter(|(.., action)| {
            let maker = self.definition.maker(&action.key, spot);
            matches!(maker, Some(Maker::Before(_)))
        });
        all.extend(made.map(|(.., action)| format!("made.{}", action.key)));
        let given = self.definition.actions().filter(|(.., action)| {
            let computer = self.definition.computer(&action.key, spot);
            matches!(computer, Some(Maker::Before(_)))
        });
        all.extend(given.map(|(.., action)| format!("{RESULT}{}", action.key)));
        let told = |object: &str| {
            let mut events = self.definition.events_to(spot);
            object != self.object && events.any(|event| is_about(self.catalogue, event, object))
        };
        let objects = self.catalogue.records().iter();
        let objects = objects.map(|one| one.object.name);
        all.extend(
            objects
                .filter(|one| told(one))
                .map(|one| format!("event.{one}")),
        );
        let starts = self.definition.starts.iter();
        let origins: BTreeSet<_> = starts.clone().flat_map(|one| one.follows.keys()).collect();
        all.extend(origins.into_iter().map(|one| format!("origin.{one}")));
        let sent: BTreeSet<_> = starts
            .filter_map(|one| crm_schemas::key_of(&one.event))
            .collect();
        all.extend(sent.into_iter().map(|one| format!("started.{one}")));
        let arriving: BTreeSet<_> = self.definition.arriving(spot).collect();
        all.extend(arriving.into_iter().map(|one| format!("arrived.{one}")));
        all.push(PERSON.to_owned());
        all
    }

    /// The sources that suit a field there: what it can be a copy of, or a link to. For a day,
    /// what it can be counted from too.
    pub async fn sources_for(
        &mut self,
        tx: &mut TenantTx,
        spot: Spot<'_>,
        field: &Field,
    ) -> Result<Vec<String>> {
        let mut all = Vec::new();
        for key in self.places(spot) {
            let (catalogue, object) = (self.catalogue, self.object);
            let Some(there) = place(catalogue, object, self.definition, &key) else {
                continue;
            };
            let is_record = there.at.is_record();
            let is_it = field.object.as_deref() == Some(there.object);
            if field.kind == Kind::Record && is_record && is_it {
                all.push(key.clone());
            }
            let fields = self.fields_of(tx, &there).await?.iter();
            let suited = fields.filter(|one| same(field, one));
            all.extend(suited.map(|one| match one.key.starts_with(EXTENDED) {
                true => format!("{key}.{}", one.key),
                false => format!("{key}.fields.{}", one.key),
            }));
        }
        // A link is the same told from the record, or as the record that it leads to.
        let mut seen = BTreeSet::new();
        all.retain(|key| seen.insert(key.clone()));
        Ok(all)
    }

    /// Tells all that could never work, and where it is.
    pub async fn all(&mut self, tx: &mut TenantTx, wrong: &mut Wrongs) -> Result<()> {
        for (path, spot, action) in self.definition.actions() {
            let service = crm_services::find(tx, &action.service).await;
            let service = service.map_err(|error| error.on(format!("{path}.service")));
            let Some(service) = wrong.keep(service)? else {
                continue;
            };
            if service.lasts && !self.definition.remembers {
                let refused = Error::invalid(Reason::OnlyInAutomations);
                wrong.add(refused.on(format!("{path}.service")));
                continue;
            }
            let fields = service.fields(tx, &action.context).await;
            let fields = fields.map_err(|error| error.within(&path));
            let Some(fields) = wrong.keep(fields)? else {
                continue;
            };
            wrong.keep(sending::check(action).map_err(|error| error.within(&path)))?;
            let values = format!("{path}.values");
            let on = |error: Error, key: &str| error.on(format!("{values}.{key}"));
            let known = |key: &str| fields.iter().any(|field| field.key == key);
            for key in action.values.keys().filter(|key| !known(key)) {
                wrong.add(on(Error::invalid(Reason::UnknownField), key));
            }
            let mut fixed = Vec::new();
            for field in &fields {
                match action.values.get(&field.key) {
                    None if field.required => {
                        wrong.add(on(Error::invalid(Common::Required), &field.key));
                    }
                    None => {}
                    Some(Fill::Constant { value }) => fixed.push((field, value)),
                    Some(fill) => {
                        let suits = match fill {
                            Fill::Text { .. } | Fill::Cases { .. } => {
                                self.texts(spot, action, field, fill)
                            }
                            Fill::Team(sharing) => {
                                let counted = action.counted(&field.key);
                                turns::check(tx, self.catalogue, (field, counted), sharing).await
                            }
                            _ => self.suits(tx, spot, field, fill).await,
                        };
                        let at = format!("{values}.{}", field.key);
                        wrong.keep(suits.map_err(|error| match error.field() {
                            Some(_) => error.within(&at),
                            None => error.on(at),
                        }))?;
                    }
                }
            }
            let told = |error: Error| moved(error, "inputs.", &values);
            let Err(whole) = self.constants(tx, action, &fixed).await else {
                continue;
            };
            // Each on its own: they are refused one at a time together.
            let mut alone = false;
            for one in fixed.iter().filter(|_| fixed.len() > 1) {
                let checked = self.constants(tx, action, std::slice::from_ref(one)).await;
                alone |= wrong.keep(checked.map_err(told))?.is_none();
            }
            if !alone {
                wrong.keep(Err::<(), _>(told(whole)))?;
            }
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
            Fill::Constant { .. } | Fill::Text { .. } | Fill::Cases { .. } | Fill::Team(_) => {
                Ok(())
            }
            Fill::Date { .. } => is(field.kind == Kind::Date),
            Fill::Link { source } => {
                let there = self.place(spot, source)?;
                let there = there.at.is_record().then_some(there.object);
                is(field.kind == Kind::Record
                    && there.is_some()
                    && field.object.as_deref() == there)
            }
            Fill::Copy { source } => {
                let there = self.read(tx, spot, source).await?;
                is(same(field, there))
            }
            Fill::DaysAfter { source, .. } => {
                let there = self.read(tx, spot, source).await?;
                is(field.kind == Kind::Date && there.kind == Kind::Date && !there.multiple)
            }
        }
    }

    /// The field that a source reads.
    async fn read(&mut self, tx: &mut TenantTx, spot: Spot<'_>, source: &'a str) -> Result<&Field> {
        let unsuited = || Error::invalid(Reason::UnsuitedSource);
        let (place, key) = copied(source).ok_or_else(unsuited)?;
        let place = self.place(spot, place)?;
        let mut there = self.fields_of(tx, &place).await?.iter();
        let there = there.find(|field| field.key == key);
        there.ok_or_else(|| Error::invalid(Reason::UnknownSource))
    }

    /// Whether the texts of a value can go in this field, and what each hole reads.
    fn texts(&self, spot: Spot<'_>, action: &Action, field: &Field, fill: &'a Fill) -> Result<()> {
        if field.kind != Kind::Text || field.multiple {
            return Err(Error::invalid(Reason::UnsuitedSource));
        }
        let max = longest(action, &field.key);
        for (path, text) in composing::texts(fill) {
            if field.required && text.is_empty() {
                return Err(Error::invalid(Common::Required).on(path));
            }
            // Whatever the holes give, it could only be longer.
            let typed = text.iter().map(|part| match part {
                Part::Text(typed) => typed.trim().chars().count(),
                Part::Hole(_) => 0,
            });
            if typed.sum::<usize>() > max {
                return Err(Error::invalid(Common::TooLong { max }).on(path));
            }
        }
        for (path, hole) in composing::holes(fill) {
            let kind = self.hole(spot, hole);
            let kind = kind.map_err(|error| error.on(path.as_str()))?;
            if !composing::suits(kind, hole.look) {
                return Err(Error::invalid(Reason::UnsuitedLook).on(path));
            }
        }
        Ok(())
    }

    /// What kind of information a hole reads.
    fn hole(&self, spot: Spot<'_>, hole: &'a Hole) -> Result<Information> {
        let unknown = || Error::invalid(Reason::UnknownSource);
        match composing::origin(&hole.source).ok_or_else(unknown)? {
            Origin::Step(StepFact::Name) => Ok(Information::Text),
            Origin::Step(StepFact::Left) if spot.moment != Moment::Exit => Err(unknown()),
            Origin::Step(_) => Ok(Information::Date),
            Origin::Field(place, key) => {
                let place = self.place(spot, place)?;
                if let At::Result(_) = place.at {
                    let mut given = self.results.get(place.object).into_iter().flatten();
                    let field = given.find(|one| one.key == key);
                    let shown = field.and_then(results::information);
                    return shown.map(|one| one.kind).ok_or_else(unknown);
                }
                let field = information(self.catalogue, &place, key);
                let field = field.filter(|field| !field.archived);
                field.map(|field| field.kind).ok_or_else(unknown)
            }
        }
    }

    /// A place, which has to be known at this spot.
    fn place(&self, spot: Spot<'_>, key: &'a str) -> Result<Place<'a>> {
        let unknown = || Error::invalid(Reason::UnknownSource);
        let found = place(self.catalogue, self.object, self.definition, key);
        let found = found.ok_or_else(unknown)?;
        match found.at {
            At::Result(action) if self.definition.computer(action, spot).is_none() => {
                Err(unknown())
            }
            At::Made(action) | At::Result(action)
                if [
                    self.definition.maker(action, spot),
                    self.definition.computer(action, spot),
                ]
                .contains(&Some(Maker::After)) =>
            {
                let mut actions = self.definition.actions();
                let there = actions.find(|(.., one)| one.key == action);
                let (_, there, _) = there.ok_or_else(unknown)?;
                Err(Error::invalid(Reason::MadeAfter {
                    step: there.step.labels.clone(),
                    moment: there.moment,
                    rank: there.step.turn(there.moment, there.rank) + 1,
                }))
            }
            At::Event => {
                let mut events = self.definition.events_to(spot);
                let told = found.object != self.object
                    && events.any(|event| is_about(self.catalogue, event, found.object));
                told.then_some(found).ok_or_else(unknown)
            }
            At::Arrived(event) => {
                let mut events = self.definition.arriving(spot);
                let told = events.any(|one| one == event);
                told.then_some(found).ok_or_else(unknown)
            }
            _ => Ok(found),
        }
    }

    /// Those that a place has: of a record, as an action would fill them in.
    async fn fields_of(&mut self, tx: &mut TenantTx, place: &Place<'_>) -> Result<&[Field]> {
        let object = place.object;
        if !self.fields.contains_key(object) {
            let fields = match place.at {
                At::Started(event) | At::Arrived(event) => event_fields(tx, event).await?,
                At::Person => person::fields(),
                At::Result(_) => self.results.get(object).cloned().unwrap_or_default(),
                _ => {
                    let given = Given::from([("object".to_owned(), object.to_owned())]);
                    self.creation.fields(tx, &given).await?
                }
            };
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
                Kind::Record | Kind::Member | Kind::Team => {
                    return Err(on(Reason::NoFixedRecord, &field.key));
                }
                Kind::Group | Kind::Any | Kind::File => {
                    return Err(on(Reason::UnsuitedSource, &field.key));
                }
                _ => {}
            }
        }
        let fields: Vec<Field> = fixed.iter().map(|(field, _)| (*field).clone()).collect();
        let values = fixed.iter();
        let values: Inputs = values
            .map(|(field, value)| (field.key.clone(), (*value).clone()))
            .collect();
        let values = respected(tx, &fields, &values).await?;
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
        limits(tx, self.catalogue, action, &values).await
    }
}

/// What people give with an event, under the keys that a place has them.
pub async fn event_fields(tx: &mut TenantTx, key: &str) -> Result<Vec<Field>> {
    let Some((_, definition)) = crm_schemas::event_with_fields(tx, key).await? else {
        return Ok(Vec::new());
    };
    let fields = crm_schemas::schema_fields(tx, &definition)
        .await?
        .into_iter();
    let named = fields.map(|field| Field {
        key: format!("{EXTENDED}.{}", field.key),
        ..field
    });
    Ok(named.collect())
}

/// The values once their norms are applied.
async fn respected(tx: &mut TenantTx, fields: &[Field], values: &Inputs) -> Result<Inputs> {
    let norms: Vec<String> = fields.iter().filter_map(|one| one.norm.clone()).collect();
    let norms = crm_schemas::norms(tx, &norms).await?;
    crm_services::check(fields, &norms, values)
}

/// The key of the field of the record that a field of the service fills in.
fn written<'a>(action: &'a Action, key: &'a str) -> &'a str {
    match action.makes() {
        Some(_) => key,
        None => action.filled().first().copied().unwrap_or(key),
    }
}

/// Whether this field of a record, or of a row that goes with it, is one of the company.
fn is_property(key: &str) -> bool {
    let key = row_field(key).map_or(key, |(_, field)| field);
    key.starts_with(EXTENDED)
}

/// How long a text can be in a field of the service.
fn longest(action: &Action, key: &str) -> usize {
    if action.leaves_to().is_some() {
        return crm_services::MAX_INPUT;
    }
    match is_property(written(action, key)) {
        true => crm_schemas::MAX_TEXT,
        false => text::MAX_LENGTH,
    }
}

/// What the record itself asks of the values, besides the service: the properties have
/// limits that their schema knows, and the texts of the program are short.
async fn limits(
    tx: &mut TenantTx,
    catalogue: &Catalogue,
    action: &Action,
    values: &Inputs,
) -> Result<()> {
    if action.waits() {
        // Refused now if both are always the same.
        let time = crm_services::wait_of(values);
        return time.map(drop).map_err(|error| error.within("inputs"));
    }
    if action.leaves_to().is_some() {
        let max = crm_services::MAX_INPUT;
        let long = |value: &Value| (value.as_str()).is_some_and(|text| text.chars().count() > max);
        return match values.iter().find(|(_, value)| long(value)) {
            Some((key, _)) => {
                Err(Error::invalid(Common::TooLong { max }).on(format!("inputs.{key}")))
            }
            None => Ok(()),
        };
    }
    for (key, value) in values {
        if let Value::String(typed) = value
            && !is_property(written(action, key))
        {
            text::optional(&format!("inputs.{key}"), Some(typed.clone()))?;
        }
    }
    let record = action.object().and_then(|name| catalogue.record(name).ok());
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
    let definition = match action.sends().and_then(crm_schemas::event_in) {
        Some(event) => {
            let event = crm_schemas::event_with_fields(tx, event).await?;
            event.map(|(_, definition)| definition)
        }
        None => crm_schemas::definition_of(tx, record).await?,
    };
    if let Some(definition) = definition {
        let checked = definition.validate_some(&extended, &Map::new());
        checked.map_err(|error| match action.filled().first() {
            Some(_) if action.makes().is_none() => error.on("inputs.value"),
            _ => error.within("inputs"),
        })?;
    }
    if !values.keys().any(|key| row_field(key).is_some()) {
        return Ok(());
    }
    // The properties of the rows that go with a new record have limits too.
    for linked in LinkedTable::of(tx, record).await? {
        let of_row = |key: &str| {
            let (table, field) = row_field(key)?;
            property(field).filter(|_| table == linked.key)
        };
        let given = values.iter();
        let given: Map<String, Value> = given
            .filter_map(|(key, value)| Some((of_row(key)?, value.clone())))
            .collect();
        if let Some(definition) = linked.table.definition(tx).await?
            && !given.is_empty()
        {
            let checked = definition.validate_some(&given, &Map::new());
            checked.map_err(|error| error.within(&format!("inputs.{}", linked.key)))?;
        }
    }
    Ok(())
}

/// The field that a text goes in.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ComposeTarget")]
pub struct Target {
    pub service: String,
    #[serde(default)]
    pub context: BTreeMap<String, String>,
    /// Its key, among the fields of the service.
    pub field: String,
}

impl Target {
    /// Refuses a text that the field would refuse.
    pub async fn check(self, tx: &mut TenantTx, catalogue: &Catalogue, text: &str) -> Result<()> {
        let service = crm_services::find(tx, &self.service).await?;
        let fields = service.fields(tx, &self.context).await?;
        let mut fields = fields.into_iter().filter(|field| field.key == self.field);
        let field = fields.next();
        let field = field.ok_or_else(|| Error::invalid(Reason::UnknownField))?;
        let value = Value::from(text);
        let value = if field.multiple {
            Value::Array(vec![value])
        } else {
            value
        };
        let values = Inputs::from_iter([(self.field, value)]);
        let values = respected(tx, &[field], &values).await?;
        let action = Action {
            key: String::new(),
            service: self.service,
            context: self.context,
            guard: None,
            after: None,
            find_first: false,
            values: Fills::new(),
        };
        limits(tx, catalogue, &action, &values).await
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
        // Whoever is in charge can be one of those that a field names.
        && (field.multiple == there.multiple
            || (field.multiple && matches!(field.kind, Kind::Member | Kind::Team | Kind::File)))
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
