//! An import: what it fills, and where each column of its files goes.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::events::ObjectType;
use crm_kernel::records::RecordType;
use crm_kernel::structure::FieldKind;
use crm_kernel::{Error, Named, Permission, Result, TenantTx};
use crm_schemas::{AskedPeople, Definition, Field, FieldType, Own, Table};
use crm_transactions::Base;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::convert::Form;
use crate::file::same;
use crate::plan::Values;
use crate::presets::{self, Filling};
use crate::reason::Reason;
use crate::slots::{self, ACCOUNT, JOB_TITLE, Slot};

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
    /// `name`, `extended.reference` for a field of the tenant, or `addresses.city` for what goes
    /// with the record. `None` if it is not imported.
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
    /// What the file does not say of the records that it makes, by field: the id of a member, or
    /// the key of a value.
    #[serde(default)]
    pub fixed: BTreeMap<String, String>,
    /// What completes the records that it makes, where neither a column nor `fixed` does.
    #[serde(default)]
    pub preset: Option<Uuid>,
}

/// How its records are written.
#[derive(Clone, Copy)]
pub enum Written {
    /// By the tenant that made the object.
    Own(&'static Own),
    Base(Base),
}

/// The object that an import fills, for whoever asks.
pub struct Object {
    pub written: Written,
    pub definition: Option<Definition>,
    pub records: Arc<[RecordType]>,
    tables: Vec<&'static Table>,
    /// The fields that a column can go to. A masked one is filled as any other.
    pub slots: Vec<Slot>,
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

impl Written {
    fn all(own: &[&'static Own]) -> Vec<Self> {
        let base = [Self::Base(Base::Account), Self::Base(Base::Contact)];
        let own = own.iter().map(|own| Self::Own(own));
        base.into_iter().chain(own).collect()
    }

    pub fn object(self) -> &'static ObjectType {
        match self {
            Self::Own(own) => &own.object.object,
            Self::Base(base) => base.object(),
        }
    }

    pub fn table(self) -> &'static Table {
        match self {
            Self::Own(own) => &own.table,
            Self::Base(base) => base.table(),
        }
    }

    /// To read, to write, and to archive its records.
    fn permissions(self) -> [Permission; 3] {
        match self {
            Self::Own(own) => {
                let [read, write, archive, _] = own.object.permissions;
                [read, write, archive]
            }
            Self::Base(Base::Account) => [
                crm_accounts::READ,
                crm_accounts::WRITE,
                crm_accounts::ARCHIVE,
            ],
            Self::Base(_) => [
                crm_contacts::READ,
                crm_contacts::WRITE,
                crm_contacts::ARCHIVE,
            ],
        }
    }
}

impl Object {
    /// Names of those that whoever asks can write in.
    pub async fn all(tx: &mut TenantTx) -> Result<Vec<&'static str>> {
        let all = Written::all(&crm_schemas::own_objects(tx).await?);
        let all = all.into_iter();
        let written = all.filter(|one| tx.allows(one.permissions()[1]));
        Ok(written.map(|one| one.object().name).collect())
    }

    pub async fn find(
        tx: &mut TenantTx,
        tables: &'static [Table],
        name: &str,
    ) -> Result<Option<Self>> {
        let own = crm_schemas::own_objects(tx).await?;
        let mut all = Written::all(&own).into_iter();
        let Some(written) = all.find(|one| one.object().name == name) else {
            return Ok(None);
        };
        let definition = written.table().definition(tx).await?;
        let records = tx.records().await?;
        let base = match written {
            Written::Base(base) => Some(base),
            Written::Own(_) => None,
        };
        let slots = slots::all(tx, &records, name, base, definition.as_ref()).await?;
        Ok(Some(Self {
            written,
            definition,
            records,
            tables: tables
                .iter()
                .chain(own.iter().map(|own| &own.table))
                .collect(),
            slots,
        }))
    }

    /// The same, for an import that was saved.
    pub async fn of(tx: &mut TenantTx, tables: &'static [Table], name: &str) -> Result<Self> {
        let found = Self::find(tx, tables, name).await?;
        found.ok_or_else(|| Error::conflict(Reason::ObjectGone))
    }

    pub fn name(&self) -> &'static str {
        self.written.object().name
    }

    pub fn table(&self) -> &'static Table {
        self.written.table()
    }

    pub fn write(&self) -> Permission {
        self.written.permissions()[1]
    }

    pub fn archive(&self) -> Permission {
        self.written.permissions()[2]
    }

    pub fn base(&self) -> Option<Base> {
        match self.written {
            Written::Base(base) => Some(base),
            Written::Own(_) => None,
        }
    }

    /// Whether its records are people, who can be anonymised.
    pub fn is_people(&self) -> bool {
        self.base() == Some(Base::Contact)
    }

    pub fn record(&self) -> Option<&RecordType> {
        let mut all = self.records.iter();
        all.find(|record| record.object.name == self.name())
    }

    /// What people call a record that has these values.
    pub fn title(&self, values: &Values) -> Option<String> {
        let keys: &[&str] = match self.written {
            Written::Base(Base::Contact) => &["first_name", "last_name"],
            _ => &[NAME],
        };
        let parts = keys.iter().filter_map(|key| values.get(*key)?.as_str());
        let title = parts.collect::<Vec<_>>().join(" ");
        (!title.is_empty()).then_some(title)
    }

    /// How much is told of the fields whose values are only told in part, by name.
    pub async fn masked(&self, tx: &mut TenantTx) -> Result<HashMap<String, usize>> {
        let all = crm_schemas::masked_keys(tx, self.table().target).await?;
        let all = all.into_iter();
        Ok(all
            .map(|(key, shown)| (extended_name(&key), shown))
            .collect())
    }

    pub fn slot(&self, name: &str) -> Option<&Slot> {
        self.slots.iter().find(|slot| slot.name == name)
    }

    pub fn label(&self, name: &str) -> Option<Labels> {
        Some(self.slot(name)?.labels.clone())
    }

    /// A field of the record that the tenant made, even one that no column can fill.
    pub fn property(&self, name: &str) -> Option<&Field> {
        let key = extended(name)?;
        let mut fields = self.definition.iter().flat_map(Definition::active_fields);
        fields.find(|field| field.key == key)
    }

    /// The tables of the program, and those that the tenant made.
    pub fn tables(&self) -> &[&'static Table] {
        &self.tables
    }

    /// `None` when the person does not see its records, or when it is not there any more.
    pub async fn linked(&self, tx: &mut TenantTx, slot: &Slot) -> Result<Option<Linked<'_>>> {
        let target = slot.target.as_deref().unwrap_or_default();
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
    pub async fn found_by(&self, tx: &mut TenantTx, slot: &Slot) -> Result<Vec<(String, Labels)>> {
        Ok(match slot.names() {
            Some(Named::Member) => vec![(EMAIL.to_owned(), EMAILS.into())],
            Some(Named::Team) => vec![(NAME.to_owned(), TEAM_NAMES.into())],
            None => {
                let linked = self.linked(tx, slot).await?;
                linked.map(|linked| linked.told_by()).unwrap_or_default()
            }
        })
    }

    /// Names of the required fields that nothing fills.
    fn unfilled(&self, settings: &Settings, preset: Option<&Filling>) -> Vec<Labels> {
        let columns = settings.columns.iter();
        let filled: HashSet<&str> = columns
            .filter_map(|one| one.field.as_deref())
            .chain(settings.fixed.keys().map(String::as_str))
            .chain(presets::given(preset))
            .collect();
        let has = |name: &str| filled.contains(name);
        let mut missing: Vec<Labels> = self
            .slots
            .iter()
            .filter(|slot| slot.required && !has(&slot.name))
            .map(|slot| slot.labels.clone())
            .collect();
        // One that no column can fill has none either.
        let fields = self.definition.iter().flat_map(Definition::active_fields);
        let others = fields.filter(|field| {
            let name = extended_name(&field.key);
            field.required && self.slot(&name).is_none() && !has(&name)
        });
        missing.extend(others.map(|field| field.labels.clone()));
        // An address is whole, or there is none. Its country can be that of its account.
        let mut columns = settings.columns.iter();
        if columns.any(|one| one.field.as_ref().is_some_and(|name| is_of_address(name))) {
            let needed = ["addresses.kind", "addresses.line1", "addresses.city"];
            let lacking = needed.into_iter().filter(|name| !has(name));
            missing.extend(lacking.filter_map(|name| self.label(name)));
        }
        if has(JOB_TITLE) && !has(ACCOUNT) {
            missing.extend(self.label(ACCOUNT));
        }
        missing
    }

    /// Refuses what was true when the import was saved, and is not any more.
    pub fn check_still(&self, settings: &Settings, preset: Option<&Filling>) -> Result<()> {
        let used = settings.columns.iter();
        let gone = used.filter(|column| {
            let field = column.field.as_deref();
            field.is_some_and(|field| self.slot(field).is_none())
        });
        let columns: Vec<_> = gone.map(|column| column.name.clone()).collect();
        if !columns.is_empty() {
            return Err(Error::conflict(Reason::FieldsGone { columns }));
        }
        self.check_required(settings, preset)
    }

    fn check_required(&self, settings: &Settings, preset: Option<&Filling>) -> Result<()> {
        let fields = self.unfilled(settings, preset);
        match fields.is_empty() {
            true => Ok(()),
            false => Err(Error::conflict(Reason::RequiredWithoutColumn { fields })),
        }
    }

    /// Refuses what the import says of its new records, once it is no longer there: someone who
    /// left the company, a value that was taken out of its list.
    pub async fn check_fixed(&self, tx: &mut TenantTx, settings: &Settings) -> Result<()> {
        for (name, value) in &settings.fixed {
            let slot = self.slot(name).filter(|slot| slot.is_fixable());
            let known = match slot {
                None => false,
                Some(slot) if slot.names().is_some() => match Uuid::parse_str(value) {
                    Ok(id) => {
                        let asked = AskedPeople::Ids(&[id]);
                        let found = crm_schemas::people(tx, Named::Member, asked).await?;
                        found.iter().any(|one| !one.archived)
                    }
                    Err(_) => false,
                },
                Some(slot) => {
                    let choices = slots::choices(tx, slot).await?;
                    choices.iter().any(|one| one.key == *value)
                }
            };
            if !known {
                let name = self.label(name).unwrap_or_default();
                return Err(Error::conflict(Reason::FixedGone { name }));
            }
        }
        Ok(())
    }
}

/// Whether a column for it gives an address. That it is the main one is not enough.
pub fn is_of_address(name: &str) -> bool {
    name.starts_with("addresses.") && name != "addresses.is_primary"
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

impl Settings {
    /// Cleans up what someone saves, and refuses what could not work. `before`: the preset that
    /// the import had, which stays even if this person cannot choose it.
    pub async fn validated(
        mut self,
        tx: &mut TenantTx,
        object: &Object,
        before: Option<Uuid>,
    ) -> Result<Self> {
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
            let slot = object.slot(name).ok_or_else(|| {
                let columns = vec![column.name.clone()];
                on(Error::invalid(Reason::FieldsGone { columns }))
            })?;
            if !fields.insert(name.clone()) {
                let name = object.label(name).unwrap_or_default();
                return Err(on(Error::invalid(Reason::FieldTwice { name })));
            }
            if column.clear && !slot.clears {
                return Err(on(Error::invalid(Reason::NeverEmptied)));
            }
            let kind = slot.kind;
            let forms: &[Form] = match kind {
                FieldType::Date => &Form::DATES,
                FieldType::Number => &Form::NUMBERS,
                _ => &[],
            };
            column.form = column.form.filter(|form| forms.contains(form));
            column.form = column.form.or(forms.first().copied());
            match matches!(kind, FieldType::List | FieldType::Boolean) {
                true => {
                    let known = slots::words_of(tx, slot, &BTreeMap::new()).await?;
                    let unknown = column.words.iter().find(|(_, value)| match kind {
                        FieldType::Boolean => !["true", "false"].contains(&value.as_str()),
                        _ => known.find(value) != Some(value.as_str()),
                    });
                    if let Some((word, _)) = unknown {
                        let word = word.clone();
                        return Err(on(Error::invalid(Reason::WordWithoutValue { word })));
                    }
                }
                false => column.words.clear(),
            }
            match kind == FieldType::Link {
                true => {
                    let by = object.found_by(tx, slot).await?;
                    let found = by.iter().any(|(name, _)| Some(name) == column.by.as_ref());
                    if !found {
                        return Err(on(Error::invalid(Reason::FoundByNothing)));
                    }
                }
                false => column.by = None,
            }
        }
        if fields.is_empty() {
            return Err(Error::invalid(Reason::NoColumnUsed).on("columns"));
        }
        // A column says more than what is the same for all.
        self.fixed.retain(|name, _| !fields.contains(name));
        object
            .check_fixed(tx, &self)
            .await
            .map_err(|error| error.on("fixed"))?;
        let preset = presets::chosen(tx, object, &self, before)
            .await
            .map_err(|error| error.on("preset"))?;
        object
            .check_required(&self, preset.as_ref())
            .map_err(|error| error.on("columns"))?;
        Ok(self)
    }
}
