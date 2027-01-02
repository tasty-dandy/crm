//! Puts names on raw values: see [`crm_kernel::views`]. They are all read at once, and a
//! record that the person does not see has none.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axum::http::HeaderMap;
use crm_kernel::culture::{self, Labels, Language, Names};
use crm_kernel::views::{Column, Kind, Lines};
use crm_kernel::{Context, Error, Named, Result, TenantTx, countries};
use crm_schemas::{AskedPeople, Listed as ListValue, listed, record_names};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::contract::{
    self, Choice, Field, FieldType, FieldValue, File, FilterValue, Line, LinkedRecord, Person,
};
use crate::menu::Listed;

/// The languages to tell names in.
pub struct Words {
    pub language: Language,
    reference: Language,
}

impl Words {
    /// The one that the program asks for, else that of the person, else that of the
    /// tenant.
    pub async fn of(tx: &mut TenantTx, ctx: &Context, headers: &HeaderMap) -> Result<Self> {
        let reference = culture::reference(tx).await?.language();
        Ok(Self {
            language: culture::asked(tx, ctx, headers).await?,
            reference,
        })
    }

    /// For what stays, whoever reads it later: in the language of the tenant.
    pub fn for_all(&self, labels: &Labels) -> String {
        let all = Self {
            language: self.reference,
            reference: self.reference,
        };
        all.text(labels)
    }

    pub fn text(&self, labels: &Labels) -> String {
        let name = labels
            .get(self.language)
            .or_else(|| labels.get(self.reference))
            .or_else(|| labels.iter().next().map(|(_, name)| name));
        name.unwrap_or_default().to_owned()
    }
}

pub struct Teller {
    pub words: Words,
    /// The first view that shows each type of record.
    views: HashMap<String, String>,
    lists: HashMap<String, Vec<ListValue>>,
    countries: BTreeMap<String, Option<String>>,
    people: HashMap<Uuid, Option<String>>,
    teams: HashMap<Uuid, String>,
    /// By type, then by id.
    records: HashMap<String, HashMap<Uuid, Option<String>>>,
    files: HashMap<Uuid, File>,
}

const DAYS: Names = Names::new("jours", "days", "días", "Tage", "giorni");

impl Teller {
    pub fn new(words: Words, views: &[Listed]) -> Self {
        let mut by_object = HashMap::new();
        for view in views {
            let object = view.record.object.name.to_owned();
            by_object
                .entry(object)
                .or_insert_with(|| view.summary.name.clone());
        }
        Self {
            words,
            views: by_object,
            lists: HashMap::new(),
            countries: BTreeMap::new(),
            people: HashMap::new(),
            teams: HashMap::new(),
            records: HashMap::new(),
            files: HashMap::new(),
        }
    }

    /// Names of a type of record that only programs open, by this view.
    pub fn know(&mut self, object: &str, view: &str, names: Vec<(Uuid, Labels)>) {
        self.views.insert(object.to_owned(), view.to_owned());
        let names = names.into_iter();
        let names = names.map(|(id, labels)| (id, Some(self.words.text(&labels))));
        let names: HashMap<_, _> = names.collect();
        self.records.insert(object.to_owned(), names);
    }

    pub fn view_of(&self, object: &str) -> Option<String> {
        self.views.get(object).cloned()
    }

    /// Name of a column where only its values are written, without what they count.
    pub fn title(&self, column: &Column) -> String {
        let name = self.words.text(&column.labels);
        match column.kind {
            Kind::Duration => format!("{name} ({})", DAYS.get(self.words.language)),
            _ => name,
        }
    }

    pub fn field(&self, column: &Column) -> Field {
        let fields = match &column.kind {
            Kind::Group(columns) => Some(self.fields(columns)),
            _ => None,
        };
        Field {
            name: column.key.clone(),
            label: self.title(column),
            kind: FieldType::of(&column.kind),
            multiple: column.many,
            fields,
        }
    }

    pub fn fields(&self, columns: &[Column]) -> Vec<Field> {
        columns.iter().map(|column| self.field(column)).collect()
    }

    /// The values of a list, read once.
    pub async fn list(&mut self, tx: &mut TenantTx, key: &str) -> Result<&[ListValue]> {
        if !self.lists.contains_key(key) {
            let values = listed(tx, key).await?;
            self.lists.insert(key.to_owned(), values);
        }
        Ok(&self.lists[key])
    }

    /// Those of a list that can still be chosen.
    pub async fn active(&mut self, tx: &mut TenantTx, key: &str) -> Result<Vec<FilterValue>> {
        let values = self.list(tx, key).await?.to_vec();
        let active = values.into_iter().filter(|value| !value.archived);
        let active = active.map(|value| FilterValue {
            text: self.words.text(&value.labels),
            key: value.key,
            parent: value.parent,
            unavailable: None,
        });
        Ok(active.collect())
    }

    /// Lines with the names of what they have.
    pub async fn lines(
        &mut self,
        tx: &mut TenantTx,
        columns: &[Column],
        lines: Lines,
    ) -> Result<Vec<Line>> {
        let all = lines.lines.iter().flat_map(|line| {
            let values = columns
                .iter()
                .map(|column| (column, line.values.get(&column.key)));
            values.filter_map(|(column, value)| Some((column, value?)))
        });
        let all: Vec<_> = all.collect();
        self.learn(tx, &all).await?;
        let lines = lines.lines.iter().map(|line| Line {
            key: line.id,
            values: self.object(columns, &line.values),
        });
        Ok(lines.collect())
    }

    /// Fields of a record with their values.
    pub async fn values(
        &mut self,
        tx: &mut TenantTx,
        columns: &[Column],
        values: &Map<String, Value>,
    ) -> Result<Vec<FieldValue>> {
        let all = columns
            .iter()
            .map(|column| (column, values.get(&column.key)));
        let all: Vec<_> = all
            .filter_map(|(column, value)| Some((column, value?)))
            .collect();
        self.learn(tx, &all).await?;
        let fields = columns.iter().map(|column| FieldValue {
            field: self.field(column),
            value: self.tell(column, &contract::value_of(column, values)),
        });
        Ok(fields.collect())
    }

    /// Reads the names that it takes to tell these values, and that it does not know yet.
    pub async fn learn(&mut self, tx: &mut TenantTx, all: &[(&Column, &Value)]) -> Result<()> {
        let mut needed = Needed::default();
        for (column, value) in all {
            needed.add(column, value);
        }
        for key in needed.lists {
            self.list(tx, &key).await?;
        }
        for code in needed.countries {
            if !self.countries.contains_key(&code) {
                let name = countries::name(tx, &code, self.words.language).await?;
                self.countries.insert(code, name);
            }
        }
        let teams = needed.teams.into_iter();
        let teams: Vec<Uuid> = teams.filter(|id| !self.teams.contains_key(id)).collect();
        if !teams.is_empty() {
            let asked = AskedPeople::Ids(&teams);
            let found = crm_schemas::people(tx, Named::Team, asked).await?;
            self.teams
                .extend(found.into_iter().map(|one| (one.id, one.name)));
        }
        let people = needed.people.into_iter();
        let people: Vec<Uuid> = people.filter(|id| !self.people.contains_key(id)).collect();
        if !people.is_empty() {
            let names: Vec<(Uuid, String)> =
                sqlx::query_as("SELECT user_id, name FROM kernel.members WHERE user_id = ANY ($1)")
                    .bind(&people)
                    .fetch_all(tx.conn())
                    .await?;
            self.people.extend(people.into_iter().map(|id| (id, None)));
            let names = names.into_iter().map(|(id, name)| (id, Some(name)));
            self.people.extend(names);
        }
        let files = needed.files.into_iter();
        let files: Vec<Uuid> = files.filter(|id| !self.files.contains_key(id)).collect();
        if !files.is_empty() {
            let found = crm_schemas::file_details(tx, &files).await?;
            let found = found.iter().map(|file| (file.id, File::from(file)));
            self.files.extend(found);
        }
        let records = tx.records().await?;
        for (object, ids) in needed.records {
            let known = self.records.entry(object.clone()).or_default();
            let ids: Vec<Uuid> = ids
                .into_iter()
                .filter(|id| !known.contains_key(id))
                .collect();
            let record = records.iter().find(|one| one.object.name == object);
            known.extend(ids.iter().map(|id| (*id, None)));
            if let Some(record) = record.filter(|_| !ids.is_empty()) {
                let names = record_names(tx, record, &ids).await?;
                known.extend(names.into_iter().map(|(id, name)| (id, Some(name))));
            }
        }
        Ok(())
    }

    fn object(&self, columns: &[Column], values: &Map<String, Value>) -> BTreeMap<String, Value> {
        let told = columns.iter().map(|column| {
            let value = self.tell(column, &contract::value_of(column, values));
            (column.key.clone(), value)
        });
        told.collect()
    }

    /// The value as programs read it, once its names are known: see [`Self::learn`].
    pub fn tell(&self, column: &Column, value: &Value) -> Value {
        if column.many {
            let values = value.as_array().map_or(&[][..], Vec::as_slice);
            let values = values.iter().map(|value| self.one(&column.kind, value));
            return values.collect();
        }
        self.one(&column.kind, value)
    }

    fn one(&self, kind: &Kind, value: &Value) -> Value {
        if value.is_null() {
            return Value::Null;
        }
        let text = value.as_str().unwrap_or_default();
        let choice = |name: Option<String>| {
            json!(Choice {
                key: text.to_owned(),
                text: name.unwrap_or_else(|| text.to_owned()),
            })
        };
        match kind {
            Kind::Choice(choices) => {
                let name = choices.name(text);
                choice(name.map(|labels| self.words.text(&labels)))
            }
            Kind::List(key) => {
                let mut values = self.lists.get(key).into_iter().flatten();
                let found = values.find(|one| one.key == text);
                choice(found.map(|one| self.words.text(&one.labels)))
            }
            Kind::Country => choice(self.countries.get(text).cloned().flatten()),
            Kind::Person => match text.parse() {
                Ok(key) => json!(Person {
                    key,
                    name: self.people.get(&key).cloned().flatten(),
                }),
                Err(_) => Value::Null,
            },
            Kind::Team => choice(
                text.parse()
                    .ok()
                    .and_then(|id| self.teams.get(&id).cloned()),
            ),
            Kind::Record(object) => match text.parse() {
                Ok(key) => json!(LinkedRecord {
                    key,
                    name: self
                        .records
                        .get(object)
                        .and_then(|known| known.get(&key).cloned().flatten()),
                    view: self.view_of(object),
                }),
                Err(_) => Value::Null,
            },
            Kind::File => match text.parse::<Uuid>() {
                Ok(key) => json!(self.files.get(&key)),
                Err(_) => Value::Null,
            },
            Kind::Group(columns) => match value {
                Value::Object(values) => json!(self.object(columns, values)),
                _ => Value::Null,
            },
            Kind::Labels => json!(self.words.text(&labels(value))),
            Kind::Named => json!(Choice {
                key: value["key"].as_str().unwrap_or_default().to_owned(),
                text: self.words.text(&labels(&value["labels"])),
            }),
            Kind::Text
            | Kind::Url
            | Kind::Number
            | Kind::Duration
            | Kind::Boolean
            | Kind::Date
            | Kind::Moment
            | Kind::Raw => value.clone(),
        }
    }
}

fn labels(value: &Value) -> Labels {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// What there is to read for some values.
#[derive(Default)]
struct Needed {
    lists: BTreeSet<String>,
    countries: BTreeSet<String>,
    people: BTreeSet<Uuid>,
    teams: BTreeSet<Uuid>,
    records: BTreeMap<String, BTreeSet<Uuid>>,
    files: BTreeSet<Uuid>,
}

impl Needed {
    fn add(&mut self, column: &Column, value: &Value) {
        match value {
            Value::Null => {}
            Value::Array(values) if column.many => {
                for value in values {
                    self.one(&column.kind, value);
                }
            }
            _ => self.one(&column.kind, value),
        }
    }

    fn one(&mut self, kind: &Kind, value: &Value) {
        let text = value.as_str().unwrap_or_default();
        let id = || text.parse::<Uuid>().ok();
        match kind {
            Kind::List(key) => {
                self.lists.insert(key.clone());
            }
            Kind::Country => {
                self.countries.insert(text.to_owned());
            }
            Kind::Person => self.people.extend(id()),
            Kind::Team => self.teams.extend(id()),
            Kind::File => self.files.extend(id()),
            Kind::Record(object) => {
                self.records.entry(object.clone()).or_default().extend(id());
            }
            Kind::Group(columns) => {
                for column in columns {
                    self.add(column, &value[&column.key]);
                }
            }
            _ => {}
        }
    }
}

/// An id given by a program.
pub fn id(text: &str) -> Result<Uuid> {
    text.parse().map_err(|_| Error::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_record_has_no_name() {
        let words = Words {
            language: Language::En,
            reference: Language::Fr,
        };
        let teller = Teller::new(words, &[]);
        let id = Uuid::nil();
        let account = Kind::Record("account".to_owned());
        let told = teller.one(&account, &json!(id));
        assert_eq!(told, json!({ "key": id, "name": null, "view": null }));
        assert_eq!(teller.one(&account, &Value::Null), Value::Null);
        // Names are told in the language of the tenant when they have no other.
        let named = json!({ "key": "new", "labels": { "fr": "Neuf" } });
        let told = teller.one(&Kind::Named, &named);
        assert_eq!(told, json!({ "key": "new", "text": "Neuf" }));
    }
}
