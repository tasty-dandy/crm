//! The services that the CRM proposes on its records, those of the program and those of
//! the objects that the company makes. None knows any type of record: the context names
//! it, and its fields are read when they are asked for.

use crm_kernel::culture::Names;
use crm_kernel::records::{self, EXTENDED, RecordType, Values};
use crm_kernel::structure::{FieldKind, Shown};
use crm_kernel::{Error, IN_CHARGE, Permission, Result, TenantTx};
use crm_schemas::{Definition, FieldType};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::Reason;
use crate::base::{Choice, Expected, Field, Given, Kind};
use crate::call::Inputs;
use crate::model::Found;

/// Starts the full name of those of the CRM.
pub const CRM: &str = "crm";
/// Type of object of the people of the company.
const USER: &str = "user";

/// What they are given besides the fields of a record, and what they give.
pub const RECORD: &str = "record";
const VALUE: &str = "value";
const MEMBER: &str = "user";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Native {
    CreateRecord,
    FillField,
    AssignOwner,
}

impl Native {
    pub const ALL: [Self; 3] = [Self::CreateRecord, Self::FillField, Self::AssignOwner];

    pub fn key(self) -> &'static str {
        match self {
            Self::CreateRecord => "create_record",
            Self::FillField => "fill_field",
            Self::AssignOwner => "assign_owner",
        }
    }

    pub fn name(self) -> String {
        format!("{CRM}:{}", self.key())
    }

    pub fn names(self) -> Names {
        match self {
            Self::CreateRecord => Names::new(
                "Créer une fiche",
                "Create a record",
                "Crear una ficha",
                "Eintrag erstellen",
                "Creare una scheda",
            ),
            Self::FillField => Names::new(
                "Remplir un champ",
                "Fill in a field",
                "Rellenar un campo",
                "Feld ausfüllen",
                "Compilare un campo",
            ),
            Self::AssignOwner => Names::new(
                "Désigner un responsable",
                "Assign an owner",
                "Designar un responsable",
                "Verantwortliche Person festlegen",
                "Designare un responsabile",
            ),
        }
    }

    pub fn context(self) -> &'static [Expected] {
        match self {
            Self::CreateRecord | Self::AssignOwner => &[Expected::Object],
            Self::FillField => &[Expected::Object, Expected::Field],
        }
    }

    /// What it works on. Refused if it is not told, or not there any more.
    pub async fn within(self, tx: &mut TenantTx, given: &Given) -> Result<Within> {
        for expected in self.context() {
            if given.get(expected.key()).is_none_or(|told| told.is_empty()) {
                return Err(refused(Reason::ContextMissing, *expected));
            }
        }
        let told = |expected: Expected| given.get(expected.key()).map(String::as_str);
        let records = tx.records().await?;
        let mut all = records.iter();
        let record = all.find(|record| Some(record.object.name) == told(Expected::Object));
        let record = record
            .cloned()
            .ok_or_else(|| refused(Reason::ContextUnknown, Expected::Object))?;
        if self == Self::AssignOwner && record.in_charge.is_none() {
            return Err(refused(Reason::ContextUnknown, Expected::Object));
        }
        let definition = match self {
            Self::AssignOwner => None,
            _ => crm_schemas::definition_of(tx, &record).await?,
        };
        let fields = fields_of(&records, &record, definition.as_ref());
        let field = match self {
            Self::FillField => {
                let mut fields = fields.iter();
                let field = fields.find(|field| Some(&*field.key) == told(Expected::Field));
                let field = field.ok_or_else(|| refused(Reason::ContextUnknown, Expected::Field));
                Some(field?.clone())
            }
            _ => None,
        };
        Ok(Within {
            native: self,
            record,
            definition,
            fields,
            field,
        })
    }
}

pub fn refused(reason: Reason, what: Expected) -> Error {
    Error::invalid(reason).on(format!("context.{}", what.key()))
}

/// A service, and what it works on.
pub struct Within {
    native: Native,
    record: RecordType,
    definition: Option<Definition>,
    /// All those of the record.
    fields: Vec<Field>,
    /// The one that the context tells.
    field: Option<Field>,
}

/// What a service does, once it is known to be right.
pub struct Act {
    record: RecordType,
    /// Adds a record otherwise.
    id: Option<Uuid>,
    values: Values,
    /// The field that is written, and the key that it was given with.
    from: Option<(String, &'static str)>,
}

impl Act {
    pub fn needs(&self) -> Option<Permission> {
        self.record.write
    }
}

impl Within {
    pub fn fields(&self) -> Vec<Field> {
        let record = || {
            Field {
                object: Some(self.record.object.name.to_owned()),
                ..Field::new(RECORD, self.record.object.names, Kind::Record)
            }
            .required()
        };
        match (self.native, &self.field) {
            (Native::FillField, Some(field)) => {
                let value = Field {
                    key: VALUE.to_owned(),
                    ..field.clone()
                };
                vec![record(), value.required()]
            }
            (Native::AssignOwner, _) => {
                let member = Field::new(MEMBER, IN_CHARGE.names, Kind::Member);
                vec![record(), member.required()]
            }
            _ => self.fields.clone(),
        }
    }

    /// `given` suits the fields. The properties also have limits, which their schema
    /// knows.
    pub fn act(self, given: &Inputs) -> Result<Act> {
        let target = match (self.native, &self.field) {
            (Native::CreateRecord, _) => None,
            (Native::FillField, Some(field)) => Some((field.key.clone(), VALUE)),
            _ => Some((IN_CHARGE.key.to_owned(), MEMBER)),
        };
        let Some((field, from)) = target else {
            let mut values = record_values(given);
            if let Some(Value::Object(extended)) = values.get_mut(EXTENDED) {
                let checked =
                    crm_schemas::validate(self.definition.as_ref(), extended, &Map::new());
                *extended = checked.map_err(|error| error.within("inputs"))?;
            }
            return Ok(Act {
                record: self.record,
                id: None,
                values,
                from: None,
            });
        };
        let id = given.get(RECORD).and_then(Value::as_str);
        let id = id.and_then(|id| Uuid::parse_str(id).ok());
        let (Some(id), Some(value)) = (id, given.get(from)) else {
            return Err(Error::Internal(
                "a field that is required is missing".into(),
            ));
        };
        let one = |key: &str| Map::from_iter([(key.to_owned(), value.clone())]);
        let values = match property(&field) {
            None => one(&field),
            Some(key) => {
                let kind = self.field.as_ref().map(|field| field.kind);
                let mut values = one(key);
                // What is in a group or where a link leads is only known once it is there.
                if let Some(definition) = &self.definition
                    && !matches!(kind, Some(Kind::Group | Kind::Record))
                {
                    let checked = definition.validate_some(&values, &Map::new());
                    values = checked.map_err(|error| placed(error, &field, from))?;
                }
                Map::from_iter([(EXTENDED.to_owned(), Value::Object(values))])
            }
        };
        Ok(Act {
            record: self.record,
            id: Some(id),
            values,
            from: Some((field, from)),
        })
    }
}

/// What a type of record has, as fields to fill in, with the schema of its properties.
pub async fn record_fields(
    tx: &mut TenantTx,
    record: &RecordType,
) -> Result<(Vec<Field>, Option<Definition>)> {
    let definition = crm_schemas::definition_of(tx, record).await?;
    let records = tx.records().await?;
    let fields = fields_of(&records, record, definition.as_ref());
    Ok((fields, definition))
}

/// What was given for such fields, as the record takes it: see [`Values`].
pub fn record_values(given: &Map<String, Value>) -> Values {
    let mut values = Values::new();
    let mut extended = Map::new();
    for (key, value) in given {
        match property(key) {
            Some(key) => extended.insert(key.to_owned(), value.clone()),
            None => values.insert(key.clone(), value.clone()),
        };
    }
    values.insert(EXTENDED.to_owned(), Value::Object(extended));
    values
}

/// The key of a property, among its schema.
fn property(key: &str) -> Option<&str> {
    key.strip_prefix(EXTENDED)?.strip_prefix('.')
}

/// An error about a field of a record, told where its value was given. One about another
/// field of the record keeps its name.
fn placed(error: Error, field: &str, given: &str) -> Error {
    let inside = error.field().and_then(|at| at.strip_prefix(field));
    match inside {
        Some(rest) if rest.is_empty() || rest.starts_with(['.', '[']) => {
            let at = format!("inputs.{given}{rest}");
            error.on(at)
        }
        _ => error,
    }
}

/// Gives the record. Whoever calls undoes it if it fails.
pub async fn run(tx: &mut TenantTx, act: Act) -> Result<Found> {
    let object = act.record.object.name;
    let id = match (act.id, &act.from) {
        (Some(id), Some((field, given))) => {
            let changed = records::change(tx, object, id, &act.values).await;
            changed.map_err(|error| match error {
                Error::NotFound => Error::invalid(crm_schemas::Reason::UnknownRecord)
                    .on(format!("inputs.{RECORD}")),
                error => placed(error, field, given),
            })?;
            id
        }
        _ => {
            let made = records::create(tx, object, &act.values).await;
            made.map_err(|error| error.within("inputs"))?
        }
    };
    Ok(Found::from([(RECORD.to_owned(), id.to_string())]))
}

/// Those of a type of record: its own, then the properties of the company.
fn fields_of(
    records: &[RecordType],
    record: &RecordType,
    definition: Option<&Definition>,
) -> Vec<Field> {
    let shown = record.table.fields.iter();
    let own = shown.filter_map(|shown| own_field(record, shown));
    let properties = definition.into_iter().flat_map(|definition| {
        let active = definition.active_fields();
        active.map(|field| {
            let told = property_field(records, definition, field);
            Field {
                key: format!("{EXTENDED}.{}", field.key),
                ..told
            }
        })
    });
    own.chain(properties).collect()
}

fn own_field(record: &RecordType, shown: &Shown) -> Option<Field> {
    let object = record.object;
    let column = object
        .fields
        .iter()
        .find(|column| column.key == shown.key)?;
    let mut lists = record.lists.iter();
    let list = lists.find(|(table, key, _)| *table == object.table && *key == shown.key);
    let list = list.map(|(.., list)| (*list).to_owned());
    let mut links = object.links.iter();
    let leads = links.find(|(key, _)| *key == shown.key).map(|(_, to)| *to);
    let kind = match (shown.kind, leads) {
        _ if list.is_some() => Kind::List,
        (_, Some(USER)) => Kind::Member,
        (_, Some(_)) => Kind::Record,
        (FieldKind::Text | FieldKind::Url, _) => Kind::Text,
        (FieldKind::Number, _) => Kind::Number,
        (FieldKind::Boolean, _) => Kind::Boolean,
        (FieldKind::Date, _) => Kind::Date,
        (FieldKind::Choice, _) => Kind::Choice,
        (FieldKind::Country, _) => Kind::Country,
        (FieldKind::Object | FieldKind::Value, None) => return None,
    };
    let choices = shown.choices.iter().map(|choice| Choice {
        key: choice.key.to_owned(),
        labels: choice.names.into(),
    });
    Some(Field {
        required: shown.is_required(),
        list,
        choices: choices.collect(),
        object: leads
            .filter(|_| kind == Kind::Record)
            .map(ToOwned::to_owned),
        ..Field::new(shown.key, column.names, kind)
    })
}

/// What a schema asks for, as fields of a service.
pub async fn schema_fields(tx: &mut TenantTx, definition: &Definition) -> Result<Vec<Field>> {
    let records = tx.records().await?;
    let fields = definition.active_fields();
    Ok(fields
        .map(|field| property_field(&records, definition, field))
        .collect())
}

fn property_field(
    records: &[RecordType],
    definition: &Definition,
    field: &crm_schemas::Field,
) -> Field {
    let kind = match field.field_type {
        FieldType::Text => Kind::Text,
        FieldType::Number => Kind::Number,
        FieldType::Boolean => Kind::Boolean,
        FieldType::Date => Kind::Date,
        FieldType::List => Kind::List,
        FieldType::Link => Kind::Record,
        FieldType::Object => Kind::Group,
    };
    let leads = |record: &&RecordType| {
        let properties = record.object.properties.as_ref();
        properties.map(|told| told.target) == field.target.as_deref()
    };
    let object = field
        .target
        .as_ref()
        .and_then(|_| records.iter().find(leads));
    let inside = definition.nested(field).iter();
    let inside = inside.filter(|field| field.archived_at.is_none());
    Field {
        multiple: field.multiple,
        required: field.required,
        norm: field.norm.clone(),
        list: field.list.clone(),
        object: object.map(|record| record.object.name.to_owned()),
        fields: inside
            .map(|field| property_field(records, definition, field))
            .collect(),
        ..Field::new(field.key.clone(), field.labels.clone(), kind)
    }
}
