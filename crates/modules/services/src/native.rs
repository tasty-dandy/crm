//! The services that the CRM proposes on its records, those of the program and those of
//! the objects that the company makes. None knows any type of record: the context names
//! it, and its fields are read when they are asked for.

use crm_kernel::culture::Names;
use crm_kernel::records::{self, EXTENDED, RecordType, Values};
use crm_kernel::{Error, IN_CHARGE, Permission, Result, TenantTx, acts};
use crm_schemas::{Definition, property_key, record_fields, record_values, specialization_key};
use crm_transactions::{LinkedTable, Rows, apart};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::Reason;
use crate::base::{Expected, Field, Given, Kind};
use crate::call::Inputs;
use crate::model::Found;

/// Starts the full name of those of the CRM.
pub const CRM: &str = "crm";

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
        let (mut fields, definition) = match self {
            Self::AssignOwner => (Vec::new(), None),
            _ => record_fields(tx, &record).await?,
        };
        if self == Self::CreateRecord {
            fields.extend(with_rows(tx, &record).await?);
        }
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

/// What a new record can have with it: its e-mail, its address, a row of a table that the
/// company linked to it.
async fn with_rows(tx: &mut TenantTx, record: &RecordType) -> Result<Vec<Field>> {
    let mut all = Vec::new();
    for linked in LinkedTable::of(tx, record).await? {
        let mut fields = linked.fields(tx).await?;
        fields.retain(|field| {
            let kinds = [Kind::Member, Kind::Team, Kind::File, Kind::Group, Kind::Any];
            !kinds.contains(&field.kind)
        });
        // Nobody has to give any: what a row that is given lacks is refused with it.
        let fields = fields.into_iter().map(|field| Field {
            required: false,
            ..field
        });
        all.extend(fields);
    }
    Ok(all)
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
    /// What goes with a new record.
    rows: Rows,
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
            let (own, rows) = apart(given);
            let mut values = record_values(&own);
            if let Some(Value::Object(extended)) = values.get_mut(EXTENDED) {
                let checked =
                    crm_schemas::validate(self.definition.as_ref(), extended, &Map::new());
                *extended = checked.map_err(|error| error.within("inputs"))?;
            }
            return Ok(Act {
                record: self.record,
                id: None,
                values,
                rows,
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
        let values = match property_key(&field) {
            None if specialization_key(&field).is_some() => record_values(&one(&field)),
            None => one(&field),
            Some(key) => {
                let kind = self.field.as_ref().map(|field| field.kind);
                let mut values = one(key);
                // What is in a group or where a link leads is only known once it is there.
                if let Some(definition) = &self.definition
                    && !matches!(
                        kind,
                        Some(Kind::Group | Kind::Record | Kind::Member | Kind::Team | Kind::File)
                    )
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
            rows: Rows::new(),
            from: Some((field, from)),
        })
    }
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
    // Each step is judged on what the ones before it left.
    acts::next(tx);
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
            let made = made.map_err(|error| error.within("inputs"))?;
            let added = crm_transactions::add_rows(tx, &act.record, made, &act.rows).await;
            added.map_err(|error| error.within("inputs"))?;
            made
        }
    };
    Ok(Found::from([(RECORD.to_owned(), id.to_string())]))
}
