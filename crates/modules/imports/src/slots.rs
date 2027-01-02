//! The fields that a column can fill: those of the record, and those of what goes with it. An
//! account has an address on the same row, and a contact its e-mails, its phones and its
//! account.

use std::collections::BTreeMap;

use crm_kernel::culture::{Labels, Language, Names};
use crm_kernel::fields::Kind;
use crm_kernel::records::RecordType;
use crm_kernel::{IN_CHARGE, Named, Result, TenantTx, countries, fields};
use crm_schemas::{Definition, Field, FieldType};
use crm_transactions::Base;

use crate::convert::{Words, plain};
use crate::model::{NAME, extended_name};
use crate::reading::Choice;

/// Of the link of a contact with an account.
pub const ACCOUNT: &str = "accounts.account_id";
pub const JOB_TITLE: &str = "accounts.job_title";

const ACCOUNT_NAMES: Names = Names::new("Compte", "Account", "Cuenta", "Firma", "Azienda");

/// What files often call the number and the account that the screens name otherwise: the number
/// takes the name that each country gives it.
const NUMBER_TITLES: &[&str] = &[
    "SIREN",
    "Numéro RCS",
    "IDE",
    "UID",
    "Handelsregister",
    "NIF",
    "Codice fiscale",
];
const COMPANY_TITLES: &[&str] = &[
    "Société",
    "Entreprise",
    "Company",
    "Empresa",
    "Unternehmen",
    "Società",
];

fn titles(all: &[&str]) -> Vec<Labels> {
    let all = all.iter();
    all.map(|title| Labels::in_each(|_| (*title).to_owned()))
        .collect()
}

/// A field that a column can go to.
pub struct Slot {
    /// As the columns of an import write it: `name`, `extended.reference`, `addresses.city`,
    /// `emails.work`.
    pub name: String,
    /// Among the values of a row: the same, without what tells the fields of the tenant.
    pub key: String,
    pub labels: Labels,
    /// Other titles that a column for it can have.
    pub also: Vec<Labels>,
    pub kind: FieldType,
    pub choices: Choices,
    /// For a link: the name in the schemas of what it leads to.
    pub target: Option<String>,
    /// No record is made without it.
    pub required: bool,
    /// An empty cell can empty it.
    pub clears: bool,
    /// When the tenant made it.
    pub field: Option<Field>,
    /// What goes with the record and has it, with its field there. For an e-mail or a phone,
    /// its type.
    pub part: Option<(Base, String)>,
}

/// The values that a field can have, when a file writes them in words.
#[derive(Clone)]
pub enum Choices {
    None,
    YesNo,
    /// Key of a list of the tenant.
    List(String),
    /// Those of the program.
    Fixed(Vec<fields::Choice>),
    Countries,
}

impl Slot {
    /// Whether it leads to people or to teams, and not to records.
    pub fn names(&self) -> Option<Named> {
        let target = self.target.as_deref();
        target.and_then(crm_schemas::names_people)
    }

    pub fn is_masked(&self) -> bool {
        self.field.as_ref().is_some_and(|field| field.masked)
    }

    /// Whether the import can say it once for all its records: who is in charge, a value of a
    /// list.
    pub fn is_fixable(&self) -> bool {
        let chosen = !matches!(self.choices, Choices::None | Choices::YesNo);
        chosen || self.names() == Some(Named::Member)
    }

    pub fn of(&self, part: Base) -> Option<&str> {
        let (of, field) = self.part.as_ref()?;
        (*of == part).then_some(field.as_str())
    }

    fn of_tenant(field: &Field) -> Self {
        let choices = match (&field.list, field.field_type) {
            (Some(list), _) => Choices::List(list.clone()),
            (None, FieldType::Boolean) => Choices::YesNo,
            _ => Choices::None,
        };
        Self {
            name: extended_name(&field.key),
            key: field.key.clone(),
            labels: field.labels.clone(),
            also: Vec::new(),
            kind: field.field_type,
            choices,
            target: field.target.clone(),
            required: field.required,
            clears: !field.required,
            field: Some(field.clone()),
            part: None,
        }
    }

    /// Of what the program says of a field. `None` if no cell can have it.
    fn of_program(records: &[RecordType], name: &str, field: fields::Field) -> Option<Self> {
        let (kind, choices, target) = match field.kind {
            Kind::Text => (FieldType::Text, Choices::None, None),
            Kind::Number => (FieldType::Number, Choices::None, None),
            Kind::Date => (FieldType::Date, Choices::None, None),
            Kind::Boolean => (FieldType::Boolean, Choices::YesNo, None),
            Kind::Choice => (FieldType::List, Choices::Fixed(field.choices), None),
            Kind::Country => (FieldType::List, Choices::Countries, None),
            Kind::List => (FieldType::List, Choices::List(field.list?), None),
            Kind::Member => (FieldType::Link, Choices::None, Some("user".to_owned())),
            Kind::Record => {
                let object = field.object?;
                let mut records = records.iter();
                let record = records.find(|record| record.object.name == object)?;
                let target = record.object.properties?.target.to_owned();
                (FieldType::Link, Choices::None, Some(target))
            }
            Kind::Team | Kind::File | Kind::Group | Kind::Any => return None,
        };
        Some(Self {
            name: name.to_owned(),
            key: name.to_owned(),
            labels: field.labels,
            also: Vec::new(),
            kind,
            choices,
            target,
            required: false,
            clears: true,
            field: None,
            part: None,
        })
    }
}

/// « Adresse · Ville »
fn within(one: Names, field: &Labels) -> Labels {
    Labels::in_each(|language: Language| {
        let any = field.iter().next().map(|(_, name)| name);
        let name = field.get(language).or(any).unwrap_or_default();
        format!("{} · {name}", one.get(language))
    })
}

/// Those of an object, in the order of its records. A field with several values, or a group of
/// them, is in no cell.
pub async fn all(
    tx: &mut TenantTx,
    records: &[RecordType],
    name: &str,
    base: Option<Base>,
    definition: Option<&Definition>,
) -> Result<Vec<Slot>> {
    let Some(record) = records.iter().find(|record| record.object.name == name) else {
        return Ok(Vec::new());
    };
    let (fields, _) = crm_schemas::record_fields(tx, record).await?;
    let mut all = Vec::new();
    for field in fields {
        let key = field.key.clone();
        let (is_own, required) = match base {
            Some(base) => (base.is_own(&key), base.requires(&key)),
            None => ([NAME, IN_CHARGE.key].contains(&key.as_str()), key == NAME),
        };
        if let Some(slot) = Slot::of_program(records, &key, field).filter(|_| is_own) {
            all.push(Slot {
                required,
                // A new account has one, and keeps it.
                clears: !required && key != "status",
                also: match (base, key.as_str()) {
                    (Some(Base::Account), "registration_number") => titles(NUMBER_TITLES),
                    _ => Vec::new(),
                },
                ..slot
            });
        }
    }
    let fields = definition.into_iter().flat_map(Definition::active_fields);
    // A spreadsheet has no file, and nobody gives what is worked out.
    let fields = fields.filter(|field| {
        let is_simple = !matches!(field.field_type, FieldType::File | FieldType::Object);
        is_simple && !field.multiple && !field.is_calculated()
    });
    all.extend(fields.map(Slot::of_tenant));
    match base {
        Some(Base::Account) => all.extend(address(tx, records).await?),
        Some(Base::Contact) => {
            for of in [Base::Email, Base::Phone] {
                all.extend(reaches(tx, of).await?);
            }
            all.extend(account(tx, records).await?);
        }
        _ => {}
    }
    Ok(all)
}

async fn address(tx: &mut TenantTx, records: &[RecordType]) -> Result<Vec<Slot>> {
    let table = Base::Address.table();
    let mut all = Vec::new();
    for field in crm_schemas::row_fields(tx, table).await? {
        let key = field.key.clone();
        if !Base::Address.is_own(&key) {
            continue;
        }
        let alone = field.labels.clone();
        let name = format!("addresses.{key}");
        if let Some(slot) = Slot::of_program(records, &name, field) {
            all.push(Slot {
                labels: within(table.one, &alone),
                // « Type » alone could be anything.
                also: match key.as_str() {
                    "kind" => Vec::new(),
                    "line1" => vec![alone, table.one.into()],
                    _ => vec![alone],
                },
                clears: matches!(key.as_str(), "line2" | "postal_code"),
                part: Some((Base::Address, key)),
                ..slot
            });
        }
    }
    Ok(all)
}

/// One field for each type: a file has a column for the mobile, and another one for the office.
async fn reaches(tx: &mut TenantTx, of: Base) -> Result<Vec<Slot>> {
    let (list, prefix) = match of {
        Base::Email => (crm_contacts::EMAILS.types.list, "emails"),
        _ => (crm_contacts::PHONES.types.list, "phones"),
    };
    let one = of.table().one;
    let types = crm_schemas::listed(tx, list).await?;
    let types = types.into_iter().filter(|one| !one.archived);
    let slots = types.enumerate().map(|(rank, kind)| {
        let name = format!("{prefix}.{}", kind.key);
        Slot {
            key: name.clone(),
            name,
            labels: within(one, &kind.labels),
            // A file with a single one only says that it is an e-mail.
            also: match rank {
                0 => vec![one.into(), of.table().names.into()],
                _ => Vec::new(),
            },
            kind: FieldType::Text,
            choices: Choices::None,
            target: None,
            required: false,
            clears: false,
            field: None,
            part: Some((of, kind.key)),
        }
    });
    Ok(slots.collect())
}

/// Of the account of a contact, and what they do there.
async fn account(tx: &mut TenantTx, records: &[RecordType]) -> Result<Vec<Slot>> {
    // The screens show the account as a link, and not among the fields of its row.
    let leads = fields::Field {
        object: Some(crm_accounts::object().name.to_owned()),
        ..fields::Field::new("account_id", ACCOUNT_NAMES, Kind::Record)
    };
    let others = crm_schemas::row_fields(tx, Base::Link.table()).await?;
    let mut all = Vec::new();
    for field in std::iter::once(leads).chain(others) {
        let key = field.key.clone();
        if !Base::Link.is_own(&key) {
            continue;
        }
        let name = format!("accounts.{key}");
        if let Some(slot) = Slot::of_program(records, &name, field) {
            all.push(Slot {
                clears: name == JOB_TITLE,
                also: match name.as_str() {
                    ACCOUNT => titles(COMPANY_TITLES),
                    _ => Vec::new(),
                },
                part: Some((Base::Link, key)),
                ..slot
            });
        }
    }
    Ok(all)
}

/// The words that go to the values of a field, or to yes and no. `own`: what the import says
/// of other words.
pub async fn words_of(
    tx: &mut TenantTx,
    slot: &Slot,
    own: &BTreeMap<String, String>,
) -> Result<Words> {
    let listed = match &slot.choices {
        Choices::None | Choices::YesNo => return Ok(Words::yes_or_no(own)),
        Choices::List(list) => crm_schemas::listed(tx, list).await?,
        _ => Vec::new(),
    };
    let listed = listed
        .iter()
        .map(|value| (value.key.as_str(), &value.labels, value.archived));
    let fixed = choices_of_program(tx, slot).await?;
    let fixed = fixed
        .iter()
        .map(|one| (one.key.as_str(), &one.labels, false));
    let values = listed.chain(fixed).map(|(key, labels, archived)| {
        let names = labels.iter().map(|(_, name)| name).collect();
        (key, names, archived)
    });
    Ok(Words::of_list(values, own))
}

async fn choices_of_program(tx: &TenantTx, slot: &Slot) -> Result<Vec<Choice>> {
    Ok(match &slot.choices {
        Choices::Fixed(all) => all
            .iter()
            .map(|one| Choice {
                key: one.key.clone(),
                labels: one.labels.clone(),
            })
            .collect(),
        Choices::Countries => {
            let all = countries::all_names(tx).await?.into_iter();
            all.map(|(key, labels)| Choice { key, labels }).collect()
        }
        _ => Vec::new(),
    })
}

/// Those that can be chosen.
pub async fn choices(tx: &mut TenantTx, slot: &Slot) -> Result<Vec<Choice>> {
    let Choices::List(list) = &slot.choices else {
        return choices_of_program(tx, slot).await;
    };
    let values = crm_schemas::listed(tx, list).await?.into_iter();
    let values = values.filter(|value| !value.archived);
    Ok(values
        .map(|value| Choice {
            key: value.key,
            labels: value.labels,
        })
        .collect())
}

/// All those that a record can have, even the ones that were taken out of the list.
pub async fn named(tx: &mut TenantTx, slot: &Slot) -> Result<Vec<Choice>> {
    let Choices::List(list) = &slot.choices else {
        return choices_of_program(tx, slot).await;
    };
    let all = crm_schemas::listed(tx, list).await?.into_iter();
    Ok(all
        .map(|value| Choice {
            key: value.key,
            labels: value.labels,
        })
        .collect())
}

/// The values of a field that a word names, as the records have them.
pub async fn called(tx: &mut TenantTx, slot: &Slot, word: &str) -> Result<Vec<String>> {
    if let Choices::List(list) = &slot.choices {
        return in_list(tx, list, word).await;
    }
    let all = choices_of_program(tx, slot).await?.into_iter();
    let found = all.filter(|one| has(&one.labels, word));
    Ok(found.map(|one| one.key).collect())
}

/// The same in a list, with the values that were taken out of it.
pub async fn in_list(tx: &mut TenantTx, list: &str, word: &str) -> Result<Vec<String>> {
    let all = crm_schemas::listed(tx, list).await?.into_iter();
    let found = all.filter(|value| has(&value.labels, word));
    Ok(found.map(|value| value.key).collect())
}

fn has(labels: &Labels, word: &str) -> bool {
    let word = plain(word);
    let mut names = labels.iter();
    names.any(|(_, name)| plain(name).contains(&word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_of_what_goes_with_a_record_says_of_what() {
        let city = Labels::in_every_language("Ville");
        let labels = within(Base::Address.table().one, &city);
        assert_eq!(labels.get(Language::Fr), Some("Adresse · Ville"));
        assert_eq!(labels.get(Language::De), Some("Adresse · Ville"));
    }
}
