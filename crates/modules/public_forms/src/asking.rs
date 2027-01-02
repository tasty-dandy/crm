//! What a form can ask of a record, and what it says to whoever opens it: only its own
//! questions, with their own choices.

use std::collections::{BTreeSet, HashMap};

use crm_kernel::culture::Labels;
use crm_kernel::fields::{Field, Kind};
use crm_kernel::records::RecordType;
use crm_kernel::{Error, Result, TenantTx, countries};
use crm_schemas::{Definition, FieldFormat, FieldType, MirroredField, property_key};
use crm_transactions::{LinkedTable, row_field};
use serde::Serialize;
use ts_rs::TS;

use crate::form::{Form, FormInput, Question};

/// Starts the keys of what the program adds to the event of a form.
const OWN: &str = "form_";
/// Starts those of what is asked for a row of a linked table.
const ROW: &str = "form_row_";
/// The longest key that a field of an event can have.
const MAX_FIELD: usize = 63;
pub const PAGE: &str = "form_page";
pub const VERSION: &str = "form_version";
pub const CONSENT: &str = "form_consent";
pub const CAMPAIGN: [&str; 3] = ["form_utm_source", "form_utm_medium", "form_utm_campaign"];

/// The records that a form is about, with what can be asked of them.
pub struct Record {
    pub record: RecordType,
    pub fields: Vec<Field>,
    pub definition: Option<Definition>,
    /// Those whose rows can be asked for with it: the e-mails of a contact.
    pub linked: Vec<Linked>,
}

/// A table linked to these records. A form asks for one row of it at most.
pub struct Linked {
    pub table: LinkedTable,
    /// By their names among those of the record: `emails.value`.
    pub fields: Vec<Field>,
    pub definition: Option<Definition>,
}

impl Record {
    /// `None` for an object that is not there.
    pub async fn find(tx: &mut TenantTx, object: &str) -> Result<Option<Self>> {
        let records = tx.records().await?;
        let Some(record) = records
            .iter()
            .find(|one| one.object.name == object)
            .cloned()
        else {
            return Ok(None);
        };
        Ok(Some(Self::of(tx, record).await?))
    }

    async fn of(tx: &mut TenantTx, record: RecordType) -> Result<Self> {
        let (mut fields, definition) = crm_schemas::record_fields(tx, &record).await?;
        let left = left_out(definition.as_ref());
        // Those of a specialization are for the records that have it already.
        fields.retain(|field| crm_schemas::specialization_key(&field.key).is_none());
        // Nobody outside is asked for what most people of the company do not see, nor for what
        // the CRM fills in.
        fields.retain(|field| !property_key(&field.key).is_some_and(|key| left.contains(key)));
        let mut linked = Vec::new();
        for table in LinkedTable::of(tx, &record).await? {
            let definition = table.table.definition(tx).await?;
            let left = left_out(definition.as_ref());
            let mut fields = table.fields(tx).await?;
            fields.retain(|field| {
                let key = row_field(&field.key).and_then(|(_, key)| property_key(key));
                is_asked(field) && !key.is_some_and(|key| left.contains(key))
            });
            linked.push(Linked {
                table,
                fields,
                definition,
            });
        }
        Ok(Self {
            record,
            fields,
            definition,
            linked,
        })
    }

    /// Without the tables of a module that the one of the form does not need.
    pub fn within(mut self, module: &str, needs: &[String]) -> Self {
        let is_near =
            |one: &Linked| crate::store::is_in_reach(module, needs, one.table.table.target);
        self.linked.retain(is_near);
        self
    }

    /// The table that this field is of, and its name there.
    pub fn linked_of<'a>(&self, field: &'a str) -> Option<(&Linked, &'a str)> {
        let (table, key) = row_field(field)?;
        let mut linked = self.linked.iter();
        let linked = linked.find(|one| one.table.key == table)?;
        Some((linked, key))
    }

    pub fn labels(&self) -> Labels {
        self.record.object.names.into()
    }

    /// What someone outside can be asked: neither people, nor other records, nor files.
    pub fn asked(&self) -> impl Iterator<Item = &Field> {
        let rows = self.linked.iter().flat_map(|one| &one.fields);
        self.fields
            .iter()
            .filter(|field| is_asked(field))
            .chain(rows)
    }

    pub fn field(&self, key: &str) -> Option<&Field> {
        self.asked().find(|field| field.key == key)
    }

    /// What a new record needs, and that this form neither asks nor gives: what it makes
    /// waits for someone.
    pub fn lacks<'a>(&'a self, form: &'a FormInput) -> impl Iterator<Item = &'a Field> {
        let rows = self.linked.iter().flat_map(|one| &one.fields);
        let rows = rows.filter(|field| is_begun(form, field));
        self.fields.iter().chain(rows).filter(|field| {
            let asks = |one: &Question| one.field == field.key && one.required;
            field.required
                && !form.presets.contains_key(&field.key)
                && !form.questions.iter().any(asks)
                // The program chooses one.
                && !(field.kind == Kind::Choice && self.usual(&field.key))
        })
    }

    fn usual(&self, key: &str) -> bool {
        let mut shown = self.record.table.fields.iter();
        shown.any(|one| one.key == key && one.usual().is_some())
    }

    /// The fields of the event of a form: its answers, then what the program says of them.
    pub fn mirrored(&self, form: &FormInput) -> Vec<MirroredField> {
        let questions = form.questions.iter();
        let answers = questions.filter_map(|question| {
            let field = self.field(&question.field)?;
            Some(MirroredField {
                key: event_field(&question.field),
                labels: field.labels.clone(),
                field_type: event_type(field.kind),
                multiple: field.multiple && field.kind == Kind::List,
                list: field.list.clone().filter(|_| field.kind == Kind::List),
            })
        });
        let own = crate::words::OWN_FIELDS
            .iter()
            .filter(|(key, _)| match *key {
                CONSENT => form.consent.is_some(),
                PAGE | VERSION => true,
                _ => form.campaign,
            });
        let own = own.map(|(key, names)| MirroredField {
            key: (*key).to_owned(),
            labels: (*names).into(),
            field_type: match *key {
                VERSION => FieldType::Number,
                _ => FieldType::Text,
            },
            multiple: false,
            list: None,
        });
        answers.chain(own).collect()
    }
}

/// What most people of the company do not see, and what the CRM fills in.
fn left_out(definition: Option<&Definition>) -> BTreeSet<String> {
    (definition.into_iter())
        .flat_map(Definition::active_fields)
        .filter(|field| field.masked || field.is_given())
        .map(|field| field.key.clone())
        .collect()
}

/// Whether a row can have something else than this field: without it, this row could not be
/// written. Its type alone makes none.
fn is_begun(form: &FormInput, field: &Field) -> bool {
    let Some((table, key)) = row_field(&field.key) else {
        return false;
    };
    let questions = form.questions.iter().map(|one| &one.field);
    let mut others = questions.chain(form.presets.keys());
    others.any(|other| {
        row_field(other).is_some_and(|(of, other)| of == table && other != key && other != "kind")
    })
}

fn is_asked(field: &Field) -> bool {
    let is_simple = matches!(
        field.kind,
        Kind::Text
            | Kind::Number
            | Kind::Boolean
            | Kind::Date
            | Kind::Choice
            | Kind::Country
            | Kind::List
    );
    is_simple && (!field.multiple || field.kind == Kind::List)
}

/// Key of an answer in the event. Never one of those of the program.
pub fn event_field(field: &str) -> String {
    if let Some((table, field)) = row_field(field) {
        let field = property_key(field).unwrap_or(field);
        return shortened(format!("{ROW}{table}__{field}"));
    }
    let key = property_key(field).unwrap_or(field);
    match key.starts_with(OWN) {
        true => format!("answer_{key}"),
        false => key.to_owned(),
    }
}

/// A name that is too long ends with a mark of its own.
fn shortened(key: String) -> String {
    if key.len() <= MAX_FIELD {
        return key;
    }
    // FNV-1a: the same one each time, whatever the version of the program.
    let mark = key.bytes().fold(0x811c_9dc5_u32, |mark, byte| {
        (mark ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    format!("{}_{mark:08x}", &key[..MAX_FIELD - 9])
}

fn event_type(kind: Kind) -> FieldType {
    match kind {
        Kind::Number => FieldType::Number,
        Kind::Boolean => FieldType::Boolean,
        Kind::Date => FieldType::Date,
        Kind::List => FieldType::List,
        // What is chosen among those of the program is told by its key.
        _ => FieldType::Text,
    }
}

/// What someone can choose.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, rename = "PublicFormChoice")]
pub struct Choice {
    pub key: String,
    pub labels: Labels,
}

/// A question, as whoever fills in the form gets it.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "PublicFormAsked")]
pub struct Asked {
    /// Key of its answer.
    pub field: String,
    pub labels: Labels,
    pub help: Option<Labels>,
    #[serde(rename = "type")]
    #[ts(type = "\"text\" | \"number\" | \"boolean\" | \"date\" | \"choice\"")]
    pub kind: &'static str,
    /// Of a text: what a browser can help with.
    #[ts(type = "\"email\" | \"tel\" | \"url\" | \"long\" | null")]
    pub format: Option<&'static str>,
    pub multiple: bool,
    pub required: bool,
    pub choices: Vec<Choice>,
}

/// The questions of a form, in their order. One whose field is gone is not asked.
pub async fn questions(tx: &mut TenantTx, record: &Record, form: &Form) -> Result<Vec<Asked>> {
    let mut lists = Lists::new();
    let mut all = Vec::new();
    for question in &form.questions {
        let Some(field) = record.field(&question.field) else {
            continue;
        };
        let mut asked = asked(tx, record, field, &mut lists).await?;
        if let Some(labels) = &question.labels {
            asked.labels.clone_from(labels);
        }
        asked.help.clone_from(&question.help);
        asked.required = question.required;
        all.push(asked);
    }
    Ok(all)
}

/// All that a form about these records can ask, as it would be by default.
pub async fn offered(tx: &mut TenantTx, record: &Record) -> Result<Vec<Asked>> {
    let mut lists = Lists::new();
    let mut all = Vec::new();
    for field in record.asked() {
        all.push(asked(tx, record, field, &mut lists).await?);
    }
    Ok(all)
}

/// The values of each list already read.
type Lists = HashMap<String, Vec<Choice>>;

async fn asked(
    tx: &mut TenantTx,
    record: &Record,
    field: &Field,
    lists: &mut Lists,
) -> Result<Asked> {
    let choices = match (field.kind, &field.list) {
        (Kind::List, Some(list)) => {
            if !lists.contains_key(list) {
                lists.insert(list.clone(), of_list(tx, list).await?);
            }
            lists[list].clone()
        }
        (Kind::Choice, _) => {
            let choice = |(key, labels): (&String, &Labels)| Choice {
                key: key.clone(),
                labels: labels.clone(),
            };
            let choices = field.choices.iter();
            choices.map(|one| choice((&one.key, &one.labels))).collect()
        }
        (Kind::Country, _) => {
            let countries = countries::all_names(tx).await?.into_iter();
            countries
                .map(|(key, labels)| Choice { key, labels })
                .collect()
        }
        _ => Vec::new(),
    };
    Ok(Asked {
        field: field.key.clone(),
        labels: field.labels.clone(),
        help: None,
        kind: match field.kind {
            Kind::Number => "number",
            Kind::Boolean => "boolean",
            Kind::Date => "date",
            Kind::Text => "text",
            _ => "choice",
        },
        format: match field.kind {
            Kind::Text => format_of(record, &field.key),
            _ => None,
        },
        multiple: field.multiple,
        required: field.required,
        choices,
    })
}

fn format_of(record: &Record, field: &str) -> Option<&'static str> {
    let linked = record.linked_of(field);
    let (definition, name) = match linked {
        Some((linked, name)) => (&linked.definition, name),
        None => (&record.definition, field),
    };
    let Some(key) = property_key(name) else {
        return match (linked.map(|(one, _)| one.table.key), name) {
            (None, "website") => Some("url"),
            (Some("emails"), "value") => Some("email"),
            (Some("phones"), "value") => Some("tel"),
            _ => None,
        };
    };
    let mut fields = definition.iter().flat_map(Definition::active_fields);
    let field = fields.find(|one| one.key == key)?;
    if field.format == Some(FieldFormat::Multiline) {
        return Some("long");
    }
    // Only a help to type it: the norm itself tells what is right.
    let norm = field.norm.as_deref()?;
    [("mail", "email"), ("phone", "tel"), ("mobile", "tel")]
        .into_iter()
        .find_map(|(part, format)| norm.contains(part).then_some(format))
}

/// The values that can still be chosen, each after the one that it is a part of.
async fn of_list(tx: &mut TenantTx, list: &str) -> Result<Vec<Choice>> {
    let all = crm_schemas::listed(tx, list).await?;
    let mut sorted = Vec::new();
    below(&all, None, &mut sorted);
    Ok(sorted)
}

fn below(all: &[crm_schemas::Listed], parent: Option<&str>, sorted: &mut Vec<Choice>) {
    let here = all.iter().filter(|one| one.parent.as_deref() == parent);
    for one in here.filter(|one| !one.archived) {
        sorted.push(Choice {
            key: one.key.clone(),
            labels: one.labels.clone(),
        });
        below(all, Some(&one.key), sorted);
    }
}

pub fn gone() -> Error {
    Error::conflict(crm_schemas::Reason::UnknownRecord).on("object")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_never_takes_the_place_of_what_the_program_says() {
        assert_eq!(event_field("name"), "name");
        assert_eq!(event_field("extended.email"), "email");
        assert_eq!(event_field("extended.form_page"), "answer_form_page");
        assert_eq!(event_field("emails.value"), "form_row_emails__value");
        assert_eq!(event_field("emails.extended.note"), "form_row_emails__note");
        for (key, _) in crate::words::OWN_FIELDS {
            assert!(key.starts_with(OWN));
        }
    }
    #[test]
    fn a_long_name_stays_its_own() {
        let long = |end: &str| {
            event_field(&format!(
                "{}.extended.{}{end}",
                "t".repeat(40),
                "f".repeat(60)
            ))
        };
        assert_eq!(long("a").len(), MAX_FIELD);
        assert!(crm_schemas::is_key(&long("a")));
        assert_ne!(long("a"), long("b"));
    }
}
