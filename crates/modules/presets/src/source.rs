//! Where a preset can copy a value from: the tenant, the person signed in, the record that a new row
//! belongs to (its parent), and the one that this record belongs to in turn. All
//! comes from what the modules declare: the owner of a linked table, then the
//! relations that lead to a single record.
//!
//! A value is read when a form opens, and not when the preset is saved: the forms
//! follow what the source has become.

use std::collections::HashMap;

use crm_kernel::culture::{Labels, Names};
use crm_kernel::masks::Masks;
use crm_kernel::records::{EXTENDED, RecordType, Way};
use crm_kernel::{Context, Named, Result, TenantTx, auth};
use crm_schemas::{Field, FieldType, Table};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use ts_rs::TS;
use uuid::Uuid;

use crate::fillable::{self, Fillable, Kind, Target};

const COMPANY: Names = Names::new("Entreprise", "Company", "Empresa", "Unternehmen", "Azienda");
const COUNTRY: Names = Names::new(
    "Pays de référence",
    "Reference country",
    "País de referencia",
    "Referenzland",
    "Paese di riferimento",
);
const NAME: Names = Names::new("Nom", "Name", "Nombre", "Name", "Nome");
const PERSON: Names = Names::new(
    "Personne connectée",
    "Signed-in person",
    "Persona conectada",
    "Angemeldete Person",
    "Persona connessa",
);
const EMAIL: Names = Names::new("E-mail", "Email", "Correo electrónico", "E-Mail", "E-mail");
const ME: Names = Names::new("Moi", "Me", "Yo", "Ich", "Io");
const TEAM: Names = Names::new("Équipe", "Team", "Equipo", "Team", "Team");

/// The custom properties of the tenant, by target.
pub type Properties = HashMap<String, Vec<Field>>;

/// What a field can hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Slot {
    pub kind: Kind,
    /// Key of the list of its values.
    pub list: Option<String>,
    pub multiple: bool,
}

impl Slot {
    /// `None` for a group: no single value to copy. Nor for a file, or a link to a record: it
    /// is not in every environment that the preset goes to.
    pub fn of_property(field: &Field) -> Option<Self> {
        let kind = match field.field_type {
            FieldType::Text => Kind::Text,
            FieldType::Number => Kind::Number,
            FieldType::Boolean => Kind::Boolean,
            FieldType::Date => Kind::Date,
            FieldType::List => Kind::List,
            FieldType::Link => match field.names()? {
                Named::Member => Kind::Person,
                Named::Team => Kind::Team,
            },
            FieldType::File | FieldType::Object => return None,
        };
        Some(Self {
            kind,
            list: field.list.clone(),
            multiple: field.multiple,
        })
    }

    pub fn of_column(field: &Fillable) -> Self {
        Self::one(field.kind, field.list)
    }

    fn one(kind: Kind, list: Option<&str>) -> Self {
        Self {
            kind,
            list: list.map(str::to_owned),
            multiple: false,
        }
    }

    /// Whether it can have what the other holds. The choices of the program only
    /// mean something where they are.
    pub fn takes(&self, other: &Self) -> bool {
        match self.kind {
            Kind::Choice => false,
            // One can be among several.
            Kind::Person | Kind::Team => {
                self.kind == other.kind && (self.multiple || !other.multiple)
            }
            _ => self == other,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum At {
    CompanyCountry,
    CompanyName,
    PersonName,
    PersonEmail,
    PersonTeam,
    /// Themselves, and their team, for the fields that name people.
    Person,
    PersonTeamId,
    /// In the parent, or in the record that this column of the parent leads to.
    Record {
        via: Option<&'static str>,
        table: &'static Table,
        custom: bool,
    },
}

/// Something to copy into the rows of a table.
#[derive(Clone, Debug, Serialize, TS)]
#[ts(export, rename = "PresetSource")]
pub struct Source {
    /// `company.country`, `user.email`, `parent.fields.city`, `parent.extended.region`,
    /// `parent.parent.fields.name`. Never changes: the presets keep it.
    pub key: String,
    /// Where it is, from the nearest: « Compte », then « Groupe ».
    from: Vec<Labels>,
    labels: Labels,
    #[serde(flatten)]
    pub slot: Slot,
    /// No longer offered.
    pub archived: bool,
    #[serde(skip)]
    at: At,
    /// Its key where it is.
    #[serde(skip)]
    field: String,
}

impl Source {
    /// Whether it is this custom property.
    pub fn is_property(&self, target: &str, key: &str) -> bool {
        matches!(self.at, At::Record { table, custom: true, .. } if table.target == target)
            && self.field == key
    }
}

fn fixed(key: &str, from: Names, labels: Names, kind: Kind, at: At) -> Source {
    Source {
        key: key.to_owned(),
        from: vec![from.into()],
        labels: labels.into(),
        slot: Slot::one(kind, None),
        archived: false,
        at,
        field: String::new(),
    }
}

/// All that can be copied into the rows of this table.
pub fn all(
    records: &[RecordType],
    tables: &[&'static Table],
    properties: &Properties,
    target: &Target,
) -> Vec<Source> {
    let mut found = vec![
        fixed(
            "company.country",
            COMPANY,
            COUNTRY,
            Kind::Country,
            At::CompanyCountry,
        ),
        fixed("company.name", COMPANY, NAME, Kind::Text, At::CompanyName),
        fixed("user.name", PERSON, NAME, Kind::Text, At::PersonName),
        fixed("user.email", PERSON, EMAIL, Kind::Text, At::PersonEmail),
        fixed("user.team", PERSON, TEAM, Kind::Text, At::PersonTeam),
        fixed("user.id", PERSON, ME, Kind::Person, At::Person),
        fixed("user.team_id", PERSON, TEAM, Kind::Team, At::PersonTeamId),
    ];
    // A record that belongs to none has no parent.
    if target.table.name == target.table.object {
        return found;
    }
    let of_table = |table: &str| records.iter().find(|record| record.object.table == table);
    let Some(parent) = of_table(target.table.object) else {
        return found;
    };
    let mut add = |record: &RecordType, via: Option<(&str, &'static str)>, from: Vec<Labels>| {
        let mut tables_of = tables.iter().copied();
        let Some(table) = tables_of.find(|table| table.name == record.object.table) else {
            return;
        };
        let start = match via {
            Some((relation, _)) => format!("parent.{relation}"),
            None => "parent".to_owned(),
        };
        let at = |custom| At::Record {
            via: via.map(|(_, column)| column),
            table,
            custom,
        };
        let columns = fillable::find(records, tables, table.target);
        for field in columns.into_iter().flat_map(|target| target.fields) {
            found.push(Source {
                key: format!("{start}.fields.{}", field.key),
                from: from.clone(),
                labels: field.names.into(),
                slot: Slot::of_column(&field),
                archived: false,
                at: at(false),
                field: field.key.to_owned(),
            });
        }
        for field in properties.get(table.target).into_iter().flatten() {
            if let Some(slot) = Slot::of_property(field) {
                found.push(Source {
                    key: format!("{start}.extended.{}", field.key),
                    from: from.clone(),
                    labels: field.labels.clone(),
                    slot,
                    archived: field.archived_at.is_some(),
                    at: at(true),
                    field: field.key.clone(),
                });
            }
        }
    };
    let one: Labels = parent.object.names.into();
    add(parent, None, vec![one.clone()]);
    for relation in parent.relations.iter().filter(|relation| !relation.many) {
        let Way::Column(column) = relation.way else {
            continue;
        };
        if let Some(record) = records.iter().find(|r| r.object.name == relation.to) {
            let from = vec![one.clone(), relation.names.into()];
            add(record, Some((relation.key, column)), from);
        }
    }
    found
}

/// What a record has now.
pub struct Row {
    /// All those of its table, even the ones that are told to nobody.
    pub columns: Value,
    /// By the keys of its properties. The masked ones are only told in part.
    pub extended: Map<String, Value>,
    /// What these have in full. Out of sight: nothing that goes through here tells it.
    masked: HashMap<String, (Field, Value)>,
}

impl Row {
    /// Of its own field, or of a property.
    fn get(&self, key: &str, custom: bool) -> Option<&Value> {
        let value = match custom {
            true => self.extended.get(key),
            false => self.columns.get(key),
        };
        value.filter(|value| !value.is_null())
    }

    /// The same, to be written elsewhere: a mask is not a value.
    pub fn copied(&self, key: &str) -> Option<&Value> {
        self.value(key).filter(|_| self.whole(key).is_none())
    }

    /// The whole value of a masked property, `extended.iban`, with its field. Only for what
    /// leaves the CRM, once the history says so: see [`crm_schemas::note_shown`].
    pub fn whole(&self, key: &str) -> Option<&(Field, Value)> {
        let key = key.strip_prefix(EXTENDED)?.strip_prefix('.')?;
        self.masked.get(key)
    }

    /// All of them.
    pub fn all_whole(&self) -> impl Iterator<Item = &(Field, Value)> {
        self.masked.values()
    }

    /// `city`, or `extended.region` for a property.
    pub fn value(&self, key: &str) -> Option<&Value> {
        match key
            .strip_prefix(EXTENDED)
            .and_then(|key| key.strip_prefix('.'))
        {
            Some(key) => self.get(key, true),
            None => self.get(key, false),
        }
    }
}

/// Reads a record. `None` if it is not there, or if whoever asks does not see it.
pub async fn row(
    tx: &mut TenantTx,
    ctx: &Context,
    record: &RecordType,
    id: Uuid,
) -> Result<Option<Row>> {
    if !ctx.allows(record.table.read) {
        return Ok(None);
    }
    let limit = record.in_charge.and_then(|charge| {
        let owners = tx.owners_seen(charge.read)?;
        Some((charge.column, owners))
    });
    let (column, owners) = limit.unzip();
    let column = column.unwrap_or("id");
    // The names come from the modules.
    let columns: Option<Value> = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT to_jsonb(r) FROM {} r
         WHERE id = $1 AND {}",
        record.object.table,
        crm_kernel::seen(record.object.table, column, "r", 2)
    )))
    .bind(id)
    .bind(owners)
    .fetch_optional(tx.conn())
    .await?;
    let Some(mut columns) = columns else {
        return Ok(None);
    };
    let (extended, masked) = crm_schemas::values_with_masked(tx, record, id).await?;
    if let Some(columns) = columns.as_object_mut() {
        Masks::of(tx).await?.hide(record.object.table, columns);
    }
    Ok(Some(Row {
        columns,
        extended,
        masked,
    }))
}

/// What the sources have now, for a new row of this parent. One that the person
/// cannot see has nothing.
pub struct Reader<'a> {
    ctx: &'a Context,
    company: auth::Identity,
    /// `None` for an access token.
    person: Option<auth::Person>,
    parent: Option<Uuid>,
    /// Those already read, by the column of the parent that leads there.
    rows: HashMap<Option<&'static str>, Option<Row>>,
}

impl<'a> Reader<'a> {
    pub async fn new(tx: &mut TenantTx, ctx: &'a Context, parent: Option<Uuid>) -> Result<Self> {
        Ok(Self {
            ctx,
            company: auth::identity(tx).await?,
            person: auth::person(tx, ctx).await?,
            parent,
            rows: HashMap::new(),
        })
    }

    /// `parent`: the table of the parent.
    pub async fn get(
        &mut self,
        tx: &mut TenantTx,
        parent: &'static Table,
        source: &Source,
    ) -> Result<Option<Value>> {
        let person = self.person.as_ref();
        let text = |text: &String| Value::from(text.as_str());
        let (via, table, custom) = match source.at {
            At::CompanyCountry => return Ok(Some(self.company.country.as_str().into())),
            At::CompanyName => return Ok(Some(self.company.name.as_str().into())),
            At::PersonName => return Ok(person.map(|person| text(&person.name))),
            At::PersonEmail => return Ok(person.map(|person| text(&person.email))),
            At::PersonTeam => return Ok(person.and_then(|person| person.team.as_ref()).map(text)),
            At::Person => return Ok(person.map(|person| person.id.to_string().into())),
            At::PersonTeamId => {
                let team = person.and_then(|person| person.team_id);
                return Ok(team.map(|team| team.to_string().into()));
            }
            At::Record { via, table, custom } => (via, table, custom),
        };
        if !self.rows.contains_key(&None) {
            let row = self.read(tx, parent, self.parent).await?;
            self.rows.insert(None, row);
        }
        if let Some(column) = via
            && !self.rows.contains_key(&via)
        {
            let row = self.rows[&None].as_ref();
            let next = row.and_then(|row| row.columns[column].as_str()?.parse().ok());
            let row = self.read(tx, table, next).await?;
            self.rows.insert(via, row);
        }
        let row = self.rows[&via].as_ref();
        let value = row.and_then(|row| row.get(&source.field, custom));
        // A mask is not a value.
        let is_masked = custom && row.is_some_and(|row| row.masked.contains_key(&source.field));
        Ok(value.filter(|_| !is_masked).cloned())
    }

    async fn read(
        &self,
        tx: &mut TenantTx,
        table: &'static Table,
        id: Option<Uuid>,
    ) -> Result<Option<Row>> {
        let records = tx.records().await?;
        let record = records.iter().find(|r| r.object.table == table.name);
        match id.zip(record) {
            Some((id, record)) => row(tx, self.ctx, record, id).await,
            None => Ok(None),
        }
    }
}
