//! An import: what it fills, and where each column of its files goes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::Column as Own;
use crm_kernel::records::RecordType;
use crm_kernel::structure::FieldKind;
use crm_kernel::{Error, Named, Result, TenantTx};
use crm_schemas::{Definition, Field, FieldType, Table};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::convert::{Form, Words};
use crate::file::same;
use crate::reason::Reason;

pub const NAME: &str = "name";
const EXTENDED: &str = "extended.";
/// What a file tells a member of the company by.
const EMAIL: &str = "email";
const EMAILS: Names = Names::new(
    "Adresse e-mail",
    "E-mail address",
    "Correo electrónico",
    "E-Mail-Adresse",
    "Indirizzo e-mail",
);
const TEAM_NAMES: Names = Names::new(
    "Nom de l'équipe",
    "Name of the team",
    "Nombre del equipo",
    "Name des Teams",
    "Nome del team",
);

/// What becomes of a record that is already there, for all the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
#[ts(export)]
pub enum OnExisting {
    Update,
    Keep,
}

/// Where a column of the file goes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "ImportColumn")]
pub struct Column {
    /// Its title, whatever its case.
    pub name: String,
    /// `name`, or `extended.reference` for a field of the tenant. `None` if it is not imported.
    pub field: Option<String>,
    /// An empty cell empties the value, instead of leaving it.
    #[serde(default)]
    pub clear: bool,
    /// For a date or a number.
    #[serde(default)]
    pub form: Option<Form>,
    /// What other words of the file mean: the key of a value of the list, or `true` and
    /// `false`.
    #[serde(default)]
    pub words: BTreeMap<String, String>,
    /// For a link: the field of the other object that the cell has, written as `field` is.
    #[serde(default)]
    pub by: Option<String>,
}

/// What a file is read with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, rename = "ImportSettings")]
pub struct Settings {
    /// Of a file that has several. The first one without it.
    pub sheet: Option<String>,
    pub on_existing: OnExisting,
    pub columns: Vec<Column>,
}

/// The object that an import fills, for whoever asks.
pub struct Object {
    pub own: &'static crm_schemas::Own,
    pub definition: Option<Definition>,
    pub records: Arc<[RecordType]>,
    tables: Vec<&'static Table>,
}

/// A field of it that a column can go to.
pub enum Target<'a> {
    Name,
    Field(&'a Field),
}

/// The object that a link leads to.
pub struct Linked<'a> {
    pub record: &'a RecordType,
    pub table: &'static Table,
    pub definition: Option<Definition>,
}

/// The key of a field as the definitions have it. `None` for what the object has of its own.
pub fn extended(field: &str) -> Option<&str> {
    field.strip_prefix(EXTENDED)
}

pub fn extended_name(key: &str) -> String {
    format!("{EXTENDED}{key}")
}

impl Object {
    /// Those of the tenant that whoever asks can write in.
    pub async fn all(tx: &mut TenantTx) -> Result<Vec<&'static crm_schemas::Own>> {
        let all = crm_schemas::own_objects(tx).await?;
        let written = |own: &&crm_schemas::Own| tx.allows(own.object.permissions[1]);
        Ok(all.into_iter().filter(written).collect())
    }

    pub async fn find(
        tx: &mut TenantTx,
        tables: &'static [Table],
        name: &str,
    ) -> Result<Option<Self>> {
        let all = crm_schemas::own_objects(tx).await?;
        let Some(own) = all.iter().find(|own| own.object.object.name == name) else {
            return Ok(None);
        };
        Ok(Some(Self {
            own,
            definition: own.table.definition(tx).await?,
            records: tx.records().await?,
            tables: tables
                .iter()
                .chain(all.iter().map(|own| &own.table))
                .collect(),
        }))
    }

    /// The same, for an import that was saved.
    pub async fn of(tx: &mut TenantTx, tables: &'static [Table], name: &str) -> Result<Self> {
        let found = Self::find(tx, tables, name).await?;
        found.ok_or_else(|| Error::conflict(Reason::ObjectGone))
    }

    pub fn name(&self) -> &'static str {
        self.own.object.object.name
    }

    pub fn record(&self) -> Option<&RecordType> {
        let mut all = self.records.iter();
        all.find(|record| record.object.name == self.name())
    }

    /// Those with a single value, that are still there. A masked one is filled as any other. A
    /// spreadsheet has no file.
    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        let fields = self.definition.iter().flat_map(Definition::active_fields);
        fields.filter(|field| {
            !field.multiple && !matches!(field.field_type, FieldType::File | FieldType::Object)
        })
    }

    /// How much is told of the fields whose values are only told in part, by name.
    pub async fn masked(&self, tx: &mut TenantTx) -> Result<HashMap<String, usize>> {
        let all = crm_schemas::masked_keys(tx, self.own.table.target).await?;
        let all = all.into_iter();
        Ok(all
            .map(|(key, shown)| (extended_name(&key), shown))
            .collect())
    }

    pub fn target(&self, name: &str) -> Option<Target<'_>> {
        if name == NAME {
            return Some(Target::Name);
        }
        let key = extended(name)?;
        self.fields()
            .find(|field| field.key == key)
            .map(Target::Field)
    }

    pub fn label(&self, name: &str) -> Option<Labels> {
        match self.target(name)? {
            Target::Name => name_label(self.own.object.object.fields),
            Target::Field(field) => Some(field.labels.clone()),
        }
    }

    /// `None` when the person does not see its records, or when it is not there any more.
    pub async fn linked(&self, tx: &mut TenantTx, field: &Field) -> Result<Option<Linked<'_>>> {
        let target = field.target.as_deref().unwrap_or_default();
        let table = self.tables.iter().find(|table| table.target == target);
        let record = self.records.iter().find(|record| {
            let properties = record.object.properties;
            properties.is_some_and(|properties| properties.target == target)
        });
        let (Some(table), Some(record)) = (table, record) else {
            return Ok(None);
        };
        if !tx.allows(record.table.read) {
            return Ok(None);
        }
        Ok(Some(Linked {
            record,
            table,
            definition: table.definition(tx).await?,
        }))
    }

    /// What a cell can have to say where a link leads. Nothing when the person does not see the
    /// other records.
    pub async fn found_by(
        &self,
        tx: &mut TenantTx,
        field: &Field,
    ) -> Result<Vec<(String, Labels)>> {
        Ok(match field.names() {
            Some(Named::Member) => vec![(EMAIL.to_owned(), EMAILS.into())],
            Some(Named::Team) => vec![(NAME.to_owned(), TEAM_NAMES.into())],
            None => {
                let linked = self.linked(tx, field).await?;
                linked.map(|linked| linked.told_by()).unwrap_or_default()
            }
        })
    }

    /// Names of the required fields that no column fills.
    fn without_column(&self, columns: &[Column]) -> Vec<Labels> {
        let filled: HashSet<&str> = columns
            .iter()
            .filter_map(|one| one.field.as_deref())
            .collect();
        let fields = self.definition.iter().flat_map(Definition::active_fields);
        // One that no column can fill has none either.
        let required = fields.filter(|field| field.required);
        let required = required.map(|field| extended_name(&field.key));
        let missing = std::iter::once(NAME.to_owned())
            .chain(required)
            .filter(|name| !filled.contains(name.as_str()));
        let label = |name: String| {
            let all = self.definition.iter().flat_map(Definition::active_fields);
            let mut all = all.filter(|field| extended(&name) == Some(&field.key));
            match all.next() {
                Some(field) => Some(field.labels.clone()),
                None => self.label(&name),
            }
        };
        missing.filter_map(label).collect()
    }

    /// Refuses what was true when the import was saved, and is not any more.
    pub fn check_still(&self, settings: &Settings) -> Result<()> {
        let used = settings.columns.iter();
        let gone = used.filter(|column| {
            let field = column.field.as_deref();
            field.is_some_and(|field| self.target(field).is_none())
        });
        let columns: Vec<_> = gone.map(|column| column.name.clone()).collect();
        if !columns.is_empty() {
            return Err(Error::conflict(Reason::FieldsGone { columns }));
        }
        self.check_required(settings)
    }

    fn check_required(&self, settings: &Settings) -> Result<()> {
        let fields = self.without_column(&settings.columns);
        match fields.is_empty() {
            true => Ok(()),
            false => Err(Error::conflict(Reason::RequiredWithoutColumn { fields })),
        }
    }
}

fn name_label(fields: &[Own]) -> Option<Labels> {
    let name = fields.iter().find(|one| one.key == NAME)?;
    Some(name.names.into())
}

impl Linked<'_> {
    /// What tells its records apart, in one cell: its own texts and its fields.
    pub fn told_by(&self) -> Vec<(String, Labels)> {
        let own = self.record.table.fields.iter();
        let own = own.filter(|shown| matches!(shown.kind, FieldKind::Text));
        let own = own.filter_map(|shown| {
            let mut columns = self.table.columns.iter();
            let column = columns.find(|column| column.key == shown.key)?;
            Some((column.key.to_owned(), column.names.into()))
        });
        let fields = self.definition.iter().flat_map(Definition::active_fields);
        let fields = fields.filter(|field| {
            let told = matches!(field.field_type, FieldType::Text | FieldType::Number);
            told && Definition::is_key(field)
        });
        let fields = fields.map(|field| (extended_name(&field.key), field.labels.clone()));
        own.chain(fields).collect()
    }
}

/// The words that go to the values of a list, or to yes and no.
pub async fn words_of(
    tx: &mut TenantTx,
    field: &Field,
    own: &BTreeMap<String, String>,
) -> Result<Words> {
    let Some(list) = &field.list else {
        return Ok(Words::yes_or_no(own));
    };
    let values = crm_schemas::listed(tx, list).await?;
    let values = values.iter().map(|value| {
        let names = value.labels.iter().map(|(_, name)| name).collect();
        (value.key.as_str(), names, value.archived)
    });
    Ok(Words::of_list(values, own))
}

impl Settings {
    /// Cleans up what someone saves, and refuses what could not work.
    pub async fn validated(mut self, tx: &mut TenantTx, object: &Object) -> Result<Self> {
        let sheet = self.sheet.take();
        self.sheet = sheet.filter(|name| !name.trim().is_empty());
        let mut names = HashSet::new();
        let mut fields = HashSet::new();
        for (rank, column) in self.columns.iter_mut().enumerate() {
            let on = |error: Error| error.on(format!("columns[{rank}]"));
            if !names.insert(same(&column.name)) {
                let name = column.name.clone();
                return Err(on(Error::invalid(Reason::ColumnTwice { name })));
            }
            let Some(name) = &column.field else {
                *column = Column {
                    name: column.name.clone(),
                    field: None,
                    clear: false,
                    form: None,
                    words: BTreeMap::new(),
                    by: None,
                };
                continue;
            };
            let target = object.target(name).ok_or_else(|| {
                let columns = vec![column.name.clone()];
                on(Error::invalid(Reason::FieldsGone { columns }))
            })?;
            if !fields.insert(name.clone()) {
                let name = object.label(name).unwrap_or_default();
                return Err(on(Error::invalid(Reason::FieldTwice { name })));
            }
            let (field, required) = match target {
                Target::Name => (None, true),
                Target::Field(field) => (Some(field), field.required),
            };
            if column.clear && required {
                return Err(on(Error::invalid(Reason::NeverEmptied)));
            }
            let kind = field.map_or(FieldType::Text, |field| field.field_type);
            let forms: &[Form] = match kind {
                FieldType::Date => &Form::DATES,
                FieldType::Number => &Form::NUMBERS,
                _ => &[],
            };
            column.form = column.form.filter(|form| forms.contains(form));
            column.form = column.form.or(forms.first().copied());
            match field.filter(|_| matches!(kind, FieldType::List | FieldType::Boolean)) {
                Some(field) => {
                    let known = words_of(tx, field, &BTreeMap::new()).await?;
                    let unknown = column.words.iter().find(|(_, value)| match kind {
                        FieldType::Boolean => !["true", "false"].contains(&value.as_str()),
                        _ => known.find(value) != Some(value.as_str()),
                    });
                    if let Some((word, _)) = unknown {
                        let word = word.clone();
                        return Err(on(Error::invalid(Reason::WordWithoutValue { word })));
                    }
                }
                None => column.words.clear(),
            }
            match field.filter(|_| kind == FieldType::Link) {
                Some(field) => {
                    let by = object.found_by(tx, field).await?;
                    let found = by.iter().any(|(name, _)| Some(name) == column.by.as_ref());
                    if !found {
                        return Err(on(Error::invalid(Reason::FoundByNothing)));
                    }
                }
                None => column.by = None,
            }
        }
        if fields.is_empty() {
            return Err(Error::invalid(Reason::NoColumnUsed).on("columns"));
        }
        object
            .check_required(&self)
            .map_err(|error| error.on("columns"))?;
        Ok(self)
    }
}
