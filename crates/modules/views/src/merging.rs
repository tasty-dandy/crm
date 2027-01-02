//! Two records of any type become one: what differs between them, what someone chooses, and
//! what moves. See [`crm_kernel::merging`] for what each module does of its own.
//!
//! Nobody sends a value: they say from which of the two records it comes. So a masked value
//! goes from one to the other without being told to anyone. What is shown before is what
//! would happen: the merge is done, then undone.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use crm_kernel::acts;
use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::deeds::{Asks, Done, Place, ScreenAction};
use crm_kernel::fields::{Choice, Field, Kind as Takes};
use crm_kernel::http::{Json, Path, Query};
use crm_kernel::masks;
use crm_kernel::merging::{self, Merge, Moved, Question, Side};
use crm_kernel::records::{self, EXTENDED, SPECIALIZATIONS};
use crm_kernel::views::{self, Column, Kind, Sheet};
use crm_kernel::{Context, Db, Error, Permission, Reason as Common, Result, TenantTx, actor_name};
use crm_schemas::{Table, current, property_key, record_fields, record_values, specialization_key};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;
use uuid::Uuid;

use crate::deeds::{self, point};
use crate::teller::{Teller, Words};
use crate::{Program, menu, reason, sheets};

pub const MERGE: &str = "merge";

/// The other record.
const WITH: &str = "with";
/// The id of the one that stays.
const KEPT: &str = "kept";
/// Before the key of a field: from which record it comes, or which values of it stay.
const FIELDS: &str = "fields.";
/// Before the key of a [`Question`].
const ANSWERS: &str = "answers.";

const KEPT_SIDE: &str = "kept";
const OTHER_SIDE: &str = "other";

pub const MERGES: Names = Names::new(
    "Fusionner avec…",
    "Merge with…",
    "Fusionar con…",
    "Zusammenführen mit…",
    "Unisci con…",
);
const OTHER_RECORD: Names = Names::new(
    "L'autre fiche",
    "The other record",
    "La otra ficha",
    "Der andere Eintrag",
    "L'altra scheda",
);
const KEPT_RECORD: Names = Names::new(
    "Fiche gardée",
    "Record kept",
    "Ficha conservada",
    "Behaltener Eintrag",
    "Scheda conservata",
);
const EMPTY: Names = Names::new("vide", "empty", "vacío", "leer", "vuoto");
const UNSEEN: Names = Names::new(
    "Une fiche que vous ne voyez pas",
    "A record that you do not see",
    "Una ficha que usted no ve",
    "Ein Eintrag, den Sie nicht sehen",
    "Una scheda che non vede",
);

type Given = Map<String, Value>;

/// The two records, as they are now.
struct Pair {
    kept: (Uuid, Sheet),
    other: (Uuid, Sheet),
}

impl Pair {
    /// Of what was chosen on the page of a record. None as long as the other one is not.
    async fn of(tx: &mut TenantTx, place: &Place, given: &Given) -> Result<Option<Self>> {
        let Some(here) = place.on else {
            return Ok(None);
        };
        let id = |key| match given.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => {
                let id = value.as_str().and_then(|id| id.parse::<Uuid>().ok());
                let unknown = || Error::invalid(crm_schemas::Reason::UnknownRecord).on(key);
                id.map(Some).ok_or_else(unknown)
            }
        };
        let Some(with) = id(WITH)? else {
            return Ok(None);
        };
        if with == here.id {
            return Err(reason::same_record().on(WITH));
        }
        for needs in [place.record.write, place.record.archive, place.record.merge] {
            tx.context().require(needs.ok_or(Error::NotFound)?)?;
        }
        let there = Place::of(tx, place.object(), Some(with)).await;
        let there = there.map_err(|error| match error {
            Error::NotFound => Error::invalid(crm_schemas::Reason::UnknownRecord).on(WITH),
            error => error,
        })?;
        for one in [place, &there] {
            if one.open().is_none() {
                let id = one.on.map_or(here.id, |one| one.id);
                return Err(match merging::merged(tx, id).await? {
                    Some(_) => Error::conflict(Common::RecordMerged),
                    None => reason::merge_archived(),
                });
            }
        }
        let kept = match id(KEPT)? {
            Some(kept) if kept == with => with,
            Some(kept) if kept != here.id => {
                return Err(Error::invalid(crm_schemas::Reason::UnknownRecord).on(KEPT));
            }
            _ => here.id,
        };
        let other = if kept == with { here.id } else { with };
        Ok(Some(Self {
            kept: (kept, views::sheet(tx, place.object(), kept).await?),
            other: (other, views::sheet(tx, place.object(), other).await?),
        }))
    }

    /// Changes as soon as one of them does.
    fn version(&self) -> String {
        format!("{}.{}", self.kept.1.version, self.other.1.version)
    }
}

/// A field that both records have.
struct Compared {
    field: Field,
    column: Column,
    kept: Value,
    other: Value,
    /// How much is told of it, if it is masked.
    masked: Option<usize>,
}

/// What someone wants of it.
enum Wanted {
    Side(Side),
    /// Which ones, among the values of both.
    Values(Vec<usize>),
}

impl Compared {
    /// The values of both, each one once.
    fn union(&self) -> Vec<Value> {
        let mut all: Vec<Value> = Vec::new();
        for side in [&self.kept, &self.other] {
            for value in side.as_array().into_iter().flatten() {
                if !all.contains(value) {
                    all.push(value.clone());
                }
            }
        }
        all
    }

    fn is_same(&self) -> bool {
        if !self.field.multiple {
            return self.kept == self.other;
        }
        let count = |side: &Value| side.as_array().map_or(0, Vec::len);
        let all = self.union().len();
        all == count(&self.kept) && all == count(&self.other)
    }

    fn is_empty(&self) -> bool {
        self.kept.is_null() && self.other.is_null()
    }

    /// What was chosen. Until then, what the record that stays has, unless it has nothing.
    fn wanted(&self, given: &Given) -> Wanted {
        let chosen = given.get(&format!("{FIELDS}{}", self.field.key));
        if self.field.multiple {
            let all = self.union().len();
            let every = || (0..all).collect();
            let chosen = chosen.and_then(Value::as_array).map(|chosen| {
                let ranks = chosen.iter().filter_map(Value::as_str);
                let mut ranks: Vec<usize> = ranks.filter_map(|one| one.parse().ok()).collect();
                ranks.retain(|rank| *rank < all);
                ranks.sort_unstable();
                ranks.dedup();
                ranks
            });
            return Wanted::Values(chosen.unwrap_or_else(every));
        }
        Wanted::Side(match chosen.and_then(Value::as_str) {
            Some(KEPT_SIDE) => Side::Kept,
            Some(OTHER_SIDE) => Side::Other,
            _ if self.kept.is_null() => Side::Other,
            _ => Side::Kept,
        })
    }

    fn value(&self, given: &Given) -> Value {
        match self.wanted(given) {
            Wanted::Side(Side::Kept) => self.kept.clone(),
            Wanted::Side(Side::Other) => self.other.clone(),
            Wanted::Values(ranks) => {
                let all = self.union();
                let values = ranks.iter().filter_map(|rank| all.get(*rank).cloned());
                let values: Vec<Value> = values.collect();
                match values.is_empty() {
                    true => Value::Null,
                    false => Value::Array(values),
                }
            }
        }
    }

    /// What is told of it: two masked values that differ never look the same.
    fn told(&self) -> (Value, Value) {
        match self.masked {
            Some(shown) => masks::change(&self.other, &self.kept, shown),
            None => (self.other.clone(), self.kept.clone()),
        }
    }
}

/// A record leads neither to itself nor to one that is no longer there.
fn without(value: Value, both: &[String; 2]) -> Value {
    match value {
        Value::String(text) if both.contains(&text) => Value::Null,
        value => value,
    }
}

/// What a record has in all its fields, whole: never told as it is.
async fn whole(
    tx: &mut TenantTx,
    place: &Place,
    object: Option<&Table>,
    id: Uuid,
) -> Result<(Given, Vec<crm_schemas::WholeSpecialization>)> {
    let record = &place.record;
    let mut all = current(tx, record, id).await?;
    let (_, masked) = crm_schemas::values_with_masked(tx, record, id).await?;
    let masked = masked.into_iter();
    all.extend(masked.map(|(key, (_, value))| (format!("{EXTENDED}.{key}"), value)));
    let theirs = match object {
        Some(object) => crm_schemas::whole_specializations(tx, object, id).await?,
        None => Vec::new(),
    };
    for one in &theirs {
        all.extend(one.values.iter().map(|(key, value)| {
            let key = format!("{SPECIALIZATIONS}.{}.{key}", one.key);
            (key, value.clone())
        }));
    }
    Ok((all, theirs))
}

/// The fields of both records that have something somewhere.
async fn compare(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    pair: &Pair,
    given: &Given,
) -> Result<Vec<Compared>> {
    let record = &place.record;
    let every = crm_schemas::tables(tx, tables).await?;
    let object = every
        .iter()
        .find(|table| table.name == record.object.table)
        .copied();
    let (kept, theirs) = whole(tx, place, object, pair.kept.0).await?;
    let (other, others) = whole(tx, place, object, pair.other.0).await?;
    // Nothing is lost without anyone knowing: whoever may not choose there does not merge.
    let lost = others.iter().filter(|one| !one.is_open && one.active);
    for one in lost {
        let stays = theirs.iter().find(|stays| stays.key == one.key);
        let stays = stays.map(|stays| &stays.values);
        let values = one.values.iter();
        if values.into_iter().any(|(key, value)| {
            let same = stays.and_then(|stays| stays.get(key));
            same != Some(value)
        }) {
            return Err(reason::merge_unseen());
        }
    }
    let (fields, definition) = record_fields(tx, record).await?;
    let own = record.own();
    let properties = crm_schemas::columns(tx, definition.as_ref(), &own).await?;
    let special = match object {
        Some(object) => crm_schemas::specialized_columns(tx, object).await?,
        None => Vec::new(),
    };
    let mut masked: BTreeMap<String, usize> = BTreeMap::new();
    if let Some(object) = object {
        let keys = crm_schemas::masked_keys(tx, object.target).await?;
        masked.extend(
            keys.into_iter()
                .map(|(key, shown)| (format!("{EXTENDED}.{key}"), shown)),
        );
    }
    for one in &theirs {
        let keys = crm_schemas::masked_keys(tx, one.table).await?.into_iter();
        masked.extend(
            keys.map(|(key, shown)| (format!("{SPECIALIZATIONS}.{}.{key}", one.key), shown)),
        );
    }
    let both = [pair.kept.0.to_string(), pair.other.0.to_string()];
    let mut all = Vec::new();
    for field in fields {
        let column = match (property_key(&field.key), specialization_key(&field.key)) {
            (Some(key), _) => {
                let mut properties = properties.iter();
                let found = properties.find(|one| one.property.as_deref() == Some(key));
                found.cloned()
            }
            (None, Some(_)) => special.iter().find(|one| one.key == field.key).cloned(),
            (None, None) => Some(record.column(&field.key)?),
        };
        let Some(column) = column else { continue };
        let itself = field.object.as_deref() == Some(place.object());
        let value = |of: &Given| {
            let value = of.get(&field.key).cloned().unwrap_or_default();
            if itself { without(value, &both) } else { value }
        };
        let one = Compared {
            kept: value(&kept),
            other: value(&other),
            masked: masked.get(&field.key).copied(),
            column,
            field,
        };
        all.push(one);
    }
    // Which ones the record has depends on what was chosen for its other fields.
    if let Some(object) = object.filter(|_| !theirs.is_empty()) {
        let mut draft = Given::from_iter([("id".to_owned(), json!(pair.kept.0))]);
        let mut extended = Map::new();
        for one in &all {
            match (
                property_key(&one.field.key),
                specialization_key(&one.field.key),
            ) {
                (Some(key), _) => drop(extended.insert(key.to_owned(), one.value(given))),
                (None, Some(_)) => {}
                (None, None) => drop(draft.insert(one.field.key.clone(), one.value(given))),
            }
        }
        extended.retain(|_, value| !value.is_null());
        draft.insert(EXTENDED.to_owned(), Value::Object(extended));
        let active = crm_schemas::active_in(tx, object, &Value::Object(draft)).await?;
        all.retain(|one| match specialization_key(&one.field.key) {
            Some((key, _)) => {
                let open = theirs.iter().any(|one| one.key == key && one.is_open);
                open && active.contains(&key)
            }
            None => true,
        });
    }
    all.retain(|one| !one.is_empty());
    Ok(all)
}

/// What was chosen for the questions of the modules. `start`: for those without an answer yet.
fn answers(given: &Given, questions: &[Question], start: bool) -> BTreeMap<String, Side> {
    let chosen = questions.iter().filter_map(|question| {
        let chosen = given.get(&format!("{ANSWERS}{}", question.key));
        let side = match chosen.and_then(Value::as_str) {
            Some(KEPT_SIDE) => Side::Kept,
            Some(OTHER_SIDE) => Side::Other,
            _ if start => Side::Kept,
            _ => return None,
        };
        Some((question.key.clone(), side))
    });
    chosen.collect()
}

async fn questions(tx: &mut TenantTx, place: &Place, pair: &Pair) -> Result<Vec<Question>> {
    let none = BTreeMap::new();
    let merge = Merge {
        record: &place.record,
        kept: pair.kept.0,
        other: pair.other.0,
        answers: &none,
    };
    merging::questions(tx, &merge).await
}

/// What the record that stays takes from the other one.
fn taken(all: &[Compared], given: &Given) -> Given {
    let changed = all.iter().filter(|one| !one.is_same());
    let changed = changed.map(|one| (one, one.value(given)));
    let changed = changed.filter(|(one, value)| one.kept != *value);
    changed
        .map(|(one, value)| (one.field.key.clone(), value))
        .collect()
}

/// Does it. Whoever calls undoes it all if anything fails.
async fn apply(tx: &mut TenantTx, merge: &Merge<'_>, taken: &Given) -> Result<Vec<Moved>> {
    let (object, kept, other) = (merge.object(), merge.kept, merge.other);
    acts::check_merging(tx, object, kept, other).await?;
    // First: what it has that only one record can have is free from then on.
    records::set_archived(tx, object, other, true).await?;
    merging::note(tx, merge).await?;
    let moved = merging::follow_all(tx, merge).await?;
    if !taken.is_empty() {
        records::change(tx, object, kept, &record_values(taken)).await?;
    }
    merging::tell(tx, merge).await?;
    Ok(moved)
}

/// Nobody else changes the two records until the end of the transaction. Always in the same
/// order: two merges never wait for each other.
pub async fn hold(tx: &mut TenantTx, place: &Place, given: &Given) -> Result<()> {
    let with = given.get(WITH).and_then(Value::as_str);
    let with = with.and_then(|id| id.parse::<Uuid>().ok());
    let here = place.on.map(|one| one.id);
    let mut both: Vec<Uuid> = here.into_iter().chain(with).collect();
    both.sort_unstable();
    both.dedup();
    for id in both {
        deeds::hold(tx, &place.record, id).await?;
    }
    Ok(())
}

fn side_choice(key: &str, labels: Labels) -> Choice {
    Choice {
        key: key.to_owned(),
        labels,
    }
}

/// What a program is asked for. The fields that differ come once the other record is chosen.
pub async fn asks(
    tx: &mut TenantTx,
    ctx: &Context,
    tables: &'static [Table],
    place: &Place,
    given: &Given,
) -> Result<Asks> {
    let mut asks = Asks {
        fields: vec![Field {
            object: Some(place.object().to_owned()),
            ..Field::new(WITH, OTHER_RECORD, Takes::Record).required()
        }],
        ..Asks::default()
    };
    let pair = match Pair::of(tx, place, given).await {
        Ok(Some(pair)) => pair,
        Ok(None) => return Ok(asks),
        // Told with the other values that are refused.
        Err(error) if error.field() == Some(WITH) => return Ok(asks),
        Err(error) => return Err(error),
    };
    asks.start.insert(
        WITH.to_owned(),
        given.get(WITH).cloned().unwrap_or_default(),
    );
    asks.version = Some(pair.version());
    asks.confirmation = Some(confirmation(&pair));
    let names = [&pair.kept, &pair.other];
    let names = names
        .map(|(id, sheet)| side_choice(&id.to_string(), Labels::in_every_language(&sheet.name)));
    asks.fields.push(Field {
        choices: names.into(),
        ..Field::new(KEPT, KEPT_RECORD, Takes::Choice).required()
    });
    asks.start.insert(KEPT.to_owned(), json!(pair.kept.0));
    let words = Words::of(tx, ctx, &HeaderMap::new()).await?;
    let mut teller = Teller::new(words, &[]);
    for one in compare(tx, tables, place, &pair, given).await? {
        if one.is_same() {
            continue;
        }
        let key = format!("{FIELDS}{}", one.field.key);
        let (field, start) = if one.field.multiple {
            let values = Value::Array(one.union());
            let items = items(tx, &mut teller, &one.column, &values).await?;
            let choices = items.iter().enumerate().map(|(rank, item)| {
                side_choice(&rank.to_string(), told(std::slice::from_ref(item)))
            });
            let field = Field {
                multiple: true,
                choices: choices.collect(),
                ..Field::new(&key, one.field.labels.clone(), Takes::Choice)
            };
            let all: Vec<_> = (0..items.len()).map(|rank| rank.to_string()).collect();
            (field, json!(all))
        } else {
            let (other, kept) = one.told();
            let mut choices = Vec::new();
            for (side, value) in [(KEPT_SIDE, kept), (OTHER_SIDE, other)] {
                let items = items(tx, &mut teller, &one.column, &value).await?;
                choices.push(side_choice(side, told(&items)));
            }
            let start = match one.wanted(&Given::new()) {
                Wanted::Side(Side::Other) => OTHER_SIDE,
                _ => KEPT_SIDE,
            };
            let field = Field {
                choices,
                ..Field::new(&key, one.field.labels.clone(), Takes::Choice).required()
            };
            (field, json!(start))
        };
        asks.fields.push(field);
        asks.start.insert(key, start);
    }
    for question in questions(tx, place, &pair).await? {
        let choices = vec![
            side_choice(KEPT_SIDE, question.kept),
            side_choice(OTHER_SIDE, question.other),
        ];
        let key = format!("{ANSWERS}{}", question.key);
        asks.fields.push(Field {
            choices,
            ..Field::new(key, question.labels, Takes::Choice).required()
        });
    }
    Ok(asks)
}

fn confirmation(pair: &Pair) -> Labels {
    let (kept, other) = (&pair.kept.1.name, &pair.other.1.name);
    Labels::in_each(|language| match language {
        Language::Fr => format!(
            "Une fusion ne s'annule pas. « {other} » sera archivé, et renverra vers « {kept} »."
        ),
        Language::En => {
            format!("A merge cannot be undone. “{other}” will be archived, and lead to “{kept}”.")
        }
        Language::Es => {
            format!("Una fusión no se puede deshacer. «{other}» se archivará y llevará a «{kept}».")
        }
        Language::De => format!(
            "Eine Zusammenführung lässt sich nicht rückgängig machen. „{other}“ wird archiviert und führt zu „{kept}“."
        ),
        Language::It => format!(
            "Un'unione non si può annullare. «{other}» sarà archiviata e rimanderà a «{kept}»."
        ),
    })
}

/// Does it, with what was chosen.
pub async fn act(
    tx: &mut TenantTx,
    tables: &'static [Table],
    place: &Place,
    given: &Given,
) -> Result<Done> {
    let pair = Pair::of(tx, place, given).await?;
    let pair = pair.ok_or_else(|| Error::invalid(Common::Required).on(WITH))?;
    let all = compare(tx, tables, place, &pair, given).await?;
    let questions = questions(tx, place, &pair).await?;
    let answers = answers(given, &questions, false);
    let merge = Merge {
        record: &place.record,
        kept: pair.kept.0,
        other: pair.other.0,
        answers: &answers,
    };
    let taken = taken(&all, given);
    let done = apply(tx, &merge, &taken).await;
    done.map_err(|error| chosen_at(error, &questions, &taken))?;
    Ok(Done::new(place.object(), pair.kept.0))
}

/// The same error about what was chosen, and no longer about the field of the record.
fn chosen_at(error: Error, questions: &[Question], taken: &Given) -> Error {
    let Some(at) = error.field().map(str::to_owned) else {
        return error;
    };
    if questions.iter().any(|one| one.key == at) {
        return error.on(format!("{ANSWERS}{at}"));
    }
    match about(taken, &at) {
        Some(_) => error.on(format!("{FIELDS}{at}")),
        None => error,
    }
}

/// The key that an error is about: `extended.size` for `extended.size[0]`.
fn about(taken: &Given, at: &str) -> Option<String> {
    let mut keys = taken.keys();
    let found = keys.find(|key| {
        let rest = at.strip_prefix(key.as_str());
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    });
    found.cloned()
}

/// A value, or one of them, to show.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, rename = "MergeItem")]
enum Item {
    Text {
        value: String,
    },
    Number {
        value: f64,
    },
    Boolean {
        value: bool,
    },
    /// A day.
    Date {
        value: String,
    },
    /// Someone who may not see it only knows that there is one.
    Hidden,
}

impl Item {
    fn text(&self, language: Language) -> String {
        match self {
            Self::Text { value } | Self::Date { value } => value.clone(),
            Self::Number { value } => value.to_string(),
            Self::Boolean { value: true } => sheets::YES.get(language).to_owned(),
            Self::Boolean { value: false } => sheets::NO.get(language).to_owned(),
            Self::Hidden => UNSEEN.get(language).to_owned(),
        }
    }
}

/// What a program reads of a value.
fn told(items: &[Item]) -> Labels {
    if items.is_empty() {
        return EMPTY.into();
    }
    Labels::in_each(|language| {
        let texts: Vec<_> = items.iter().map(|item| item.text(language)).collect();
        texts.join(", ")
    })
}

/// None for a field that is empty.
async fn items(
    tx: &mut TenantTx,
    teller: &mut Teller,
    column: &Column,
    value: &Value,
) -> Result<Vec<Item>> {
    teller.learn(tx, &[(column, value)]).await?;
    let one = Column {
        many: false,
        ..column.clone()
    };
    let values = match value {
        Value::Null => &[][..],
        Value::Array(values) if column.many => values.as_slice(),
        value => std::slice::from_ref(value),
    };
    let values = values.iter().map(|value| {
        let told = teller.tell(&one, value);
        match (&one.kind, &told) {
            (Kind::Record(_), told) if told["name"].is_null() => Item::Hidden,
            (_, Value::Bool(value)) => Item::Boolean { value: *value },
            (Kind::Number, Value::Number(value)) => Item::Number {
                value: value.as_f64().unwrap_or_default(),
            },
            (Kind::Date, Value::String(value)) => Item::Date {
                value: value.clone(),
            },
            _ => Item::Text {
                value: sheets::words(&one, &told, teller.words.language, &|at| at.naive_utc()),
            },
        }
    });
    Ok(values.collect())
}

/// A field that is not the same in both records.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "MergeField")]
struct Differing {
    key: String,
    labels: Labels,
    /// What each record has, empty for nothing.
    kept: Vec<Item>,
    other: Vec<Item>,
    /// From which one the value comes. None for a field with several values.
    side: Option<Side>,
    /// The values of both, for a field that can have several.
    values: Option<Vec<MergeValue>>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct MergeValue {
    /// To say that it stays.
    key: String,
    item: Item,
    stays: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "MergeSame")]
struct Alike {
    key: String,
    labels: Labels,
    value: Vec<Item>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "MergeRecord")]
struct Named {
    id: Uuid,
    name: String,
}

/// What would refuse the merge.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "MergeWrong")]
struct Refused {
    /// The field that it is about.
    labels: Option<Labels>,
    /// As in a refusal.
    #[ts(type = "{ reason: string }")]
    error: Map<String, Value>,
}

/// Two records, and what would happen if they were merged as they are chosen so far.
#[derive(Serialize, TS)]
#[ts(export, rename = "MergePreview")]
pub struct Preview {
    #[ts(as = "ScreenAction")]
    merge: ScreenAction,
    kept: Named,
    other: Named,
    fields: Vec<Differing>,
    same: Vec<Alike>,
    questions: Vec<Question>,
    moved: Vec<Moved>,
    wrong: Vec<Refused>,
    /// To give back: nothing is done once one of the two changed.
    version: String,
}

/// What someone chose so far on the page of a record.
#[derive(Debug, Deserialize)]
pub struct Said {
    /// In JSON, as an action takes it.
    given: String,
}

/// A merge that someone confirmed.
#[derive(Debug, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct MergeAsked {
    /// `with`: the other record. `kept`: the one that stays. `fields.…`: `kept` or `other`, or
    /// the keys of the values that stay. `answers.…`: `kept` or `other`.
    #[ts(type = "Record<string, string | string[]>")]
    given: Map<String, Value>,
    version: String,
}

/// The record that stays.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MergeDone {
    id: Uuid,
}

/// The button, as on the page of the record. Refuses whoever may not use it.
async fn button(tx: &mut TenantTx, place: &Place) -> Result<ScreenAction> {
    let record = &place.record;
    for needs in [record.merge, record.write, record.archive] {
        tx.context().require(needs.ok_or(Error::NotFound)?)?;
    }
    if place.open().is_none() {
        let id = place.on.map(|one| one.id).ok_or(Error::NotFound)?;
        return Err(match merging::merged(tx, id).await? {
            Some(_) => Error::conflict(Common::RecordMerged),
            None => reason::merge_archived(),
        });
    }
    let needs = record.merge.ok_or(Error::NotFound)?;
    Ok(ScreenAction::from(&place.deed(tx, MERGE, MERGES, needs)))
}

/// Nothing is kept of it: the transaction ends there.
pub async fn preview(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    headers: HeaderMap,
    Path((object, id)): Path<(String, Uuid)>,
    Query(said): Query<Said>,
) -> Result<Json<Preview>> {
    let given: Given = serde_json::from_str(&said.given).map_err(|_| reason::not_values())?;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let tx = &mut tx;
    let place = Place::of(tx, &object, Some(id)).await?;
    let merge = button(tx, &place).await?;
    let pair = Pair::of(tx, &place, &given).await?;
    let pair = pair.ok_or_else(|| Error::invalid(Common::Required).on(WITH))?;
    let all = compare(tx, program.tables, &place, &pair, &given).await?;
    let words = Words::of(tx, &ctx, &headers).await?;
    let views = menu::views(tx, &ctx, &words).await?;
    let mut teller = Teller::new(words, &views);
    let (mut fields, mut same) = (Vec::new(), Vec::new());
    for one in &all {
        let (labels, column) = (one.field.labels.clone(), &one.column);
        let (other, kept) = one.told();
        if one.is_same() {
            same.push(Alike {
                key: one.field.key.clone(),
                labels,
                value: items(tx, &mut teller, column, &kept).await?,
            });
            continue;
        }
        let (mut side, mut values) = (None, None);
        match one.wanted(&given) {
            Wanted::Side(wanted) => side = Some(wanted),
            Wanted::Values(ranks) => {
                let union = Value::Array(one.union());
                let union = items(tx, &mut teller, column, &union).await?.into_iter();
                let union = union.enumerate().map(|(rank, item)| MergeValue {
                    key: rank.to_string(),
                    item,
                    stays: ranks.contains(&rank),
                });
                values = Some(union.collect());
            }
        }
        fields.push(Differing {
            key: one.field.key.clone(),
            labels,
            kept: items(tx, &mut teller, column, &kept).await?,
            other: items(tx, &mut teller, column, &other).await?,
            side,
            values,
        });
    }
    let questions = questions(tx, &place, &pair).await?;
    let (moved, wrong) = attempt(tx, &place, &pair, &all, &given, &questions).await?;
    let named = |(id, sheet): &(Uuid, Sheet)| Named {
        id: *id,
        name: sheet.name.clone(),
    };
    Ok(Json(Preview {
        merge,
        kept: named(&pair.kept),
        other: named(&pair.other),
        fields,
        same,
        questions,
        moved,
        wrong,
        version: pair.version(),
    }))
}

/// Does it, then undoes it. What moves, and everything that would refuse it: each value that
/// is refused is left out, to hear about the next one.
async fn attempt(
    tx: &mut TenantTx,
    place: &Place,
    pair: &Pair,
    all: &[Compared],
    given: &Given,
    questions: &[Question],
) -> Result<(Vec<Moved>, Vec<Refused>)> {
    let answers = answers(given, questions, true);
    let merge = Merge {
        record: &place.record,
        kept: pair.kept.0,
        other: pair.other.0,
        answers: &answers,
    };
    let mut taken = taken(all, given);
    let mut wrong = Vec::new();
    loop {
        point(tx, "SAVEPOINT merge").await?;
        let done = apply(tx, &merge, &taken).await;
        point(tx, "ROLLBACK TO SAVEPOINT merge").await?;
        let error = match done {
            Ok(moved) => return Ok((moved, wrong)),
            Err(error) if error.reason().is_none() => return Err(error),
            Err(error) => error,
        };
        let key = error.field().and_then(|at| about(&taken, at));
        let at = key.clone().or_else(|| error.field().map(str::to_owned));
        let field = at.and_then(|at| all.iter().find(|one| one.field.key == at));
        let labels = match field {
            Some(one) => Some(one.field.labels.clone()),
            None => label_of(tx, place, error.field()).await?,
        };
        wrong.push(Refused {
            labels,
            error: error.told(),
        });
        match key {
            Some(key) => drop(taken.remove(&key)),
            None => return Ok((Vec::new(), wrong)),
        }
    }
}

/// The name of a field that neither record has: it can be required since.
async fn label_of(tx: &mut TenantTx, place: &Place, at: Option<&str>) -> Result<Option<Labels>> {
    let Some(at) = at else { return Ok(None) };
    let (fields, _) = record_fields(tx, &place.record).await?;
    let mut fields = fields.into_iter();
    Ok(fields
        .find(|field| field.key == at)
        .map(|field| field.labels))
}

pub async fn merge(
    State(db): State<Db>,
    axum::Extension(program): axum::Extension<Program>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
    Json(asked): Json<MergeAsked>,
) -> Result<Json<MergeDone>> {
    let MergeAsked { given, version } = asked;
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let place = Place::of(&mut tx, &object, Some(id)).await?;
    hold(&mut tx, &place, &given).await?;
    // As it is, now that nobody changes it any more.
    let place = Place::of(&mut tx, &object, Some(id)).await?;
    button(&mut tx, &place).await?;
    if let Some(pause) = place.pause.clone() {
        return Err(Error::conflict(pause));
    }
    let pair = Pair::of(&mut tx, &place, &given).await?;
    if pair.is_some_and(|pair| pair.version() != version) {
        return Err(Error::conflict(Common::RecordChanged));
    }
    let done = act(&mut tx, program.tables, &place, &given).await?;
    tx.commit().await?;
    Ok(Json(MergeDone { id: done.id }))
}

/// What became of a record that was merged.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct MergedInto {
    /// The one that stands for it today. Its name is read apart: not everyone sees it.
    id: Uuid,
    merged_at: DateTime<Utc>,
    /// None if nobody did it, or no longer has a name.
    merged_by: Option<String>,
}

/// None for a record that was not.
pub async fn merged(
    State(db): State<Db>,
    ctx: Context,
    Path((object, id)): Path<(String, Uuid)>,
) -> Result<Json<Option<MergedInto>>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    Place::of(&mut tx, &object, Some(id)).await?;
    let Some(found) = merging::merged(&mut tx, id).await? else {
        return Ok(Json(None));
    };
    Ok(Json(Some(MergedInto {
        id: found.into_id,
        merged_at: found.merged_at,
        merged_by: actor_name(&mut tx, &found.merged_by).await?,
    })))
}
