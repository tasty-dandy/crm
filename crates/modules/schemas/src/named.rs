//! Links that lead to a member of the company, or to a team, rather than to a record. There
//! can be several in a field, that can be limited to the people of a team.
//!
//! A field can open its records to whoever it names: they see them even if their role limits
//! them to some, and nothing more. `<table>_open()` gives these records, see
//! [`crm_kernel::seen`]: it is written again each time that such a field comes or goes, see
//! [`structure`](crate::structure).

use crm_kernel::auth;
use crm_kernel::culture::Names;
use crm_kernel::records::EXTENDED;
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Error, Named, Naming, NamingPlace, Result, TenantTx, uses};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::links::LinkedRecord;
use crate::model::{Field, FieldType};
use crate::structure::{Properties, Storage};
use crate::{Definition, Reason, Table, own};

/// What such a field leads to. No object has these names.
pub const USER: &str = "user";
pub const TEAM: &str = "team";

pub const MEMBER_NAMES: Names = Names::new(
    "Membre de l'entreprise",
    "Member of the company",
    "Miembro de la empresa",
    "Mitglied des Unternehmens",
    "Membro dell'azienda",
);
pub const TEAM_NAMES: Names = Names::new("Équipe", "Team", "Equipo", "Team", "Team");
pub const AMONG: Names = Names::new("Parmi", "Among", "Entre", "Aus", "Tra");
pub const OPENS: Names = Names::new(
    "Ces personnes voient la fiche",
    "These people see the record",
    "Estas personas ven la ficha",
    "Diese Personen sehen den Eintrag",
    "Queste persone vedono la scheda",
);

pub fn named(target: &str) -> Option<Named> {
    match target {
        USER => Some(Named::Member),
        TEAM => Some(Named::Team),
        _ => None,
    }
}

impl Field {
    /// Whether it leads to members or to teams, and not to records.
    pub fn names(&self) -> Option<Named> {
        let target = self.target.as_deref();
        target
            .filter(|_| self.field_type == FieldType::Link)
            .and_then(named)
    }
}

/// What is set of such a field.
pub struct People {
    pub among: Option<Uuid>,
    pub opens: bool,
}

impl People {
    /// For a field that leads there, in a table that has records or not.
    pub async fn checked(self, tx: &mut TenantTx, target: Option<&str>) -> Result<Self> {
        let names = target.and_then(named);
        if self.opens && names.is_none() {
            return Err(Error::invalid(Reason::RuleMismatch).on("opens_record"));
        }
        if let Some(team) = self.among {
            if names != Some(Named::Member) {
                return Err(Error::invalid(Reason::RuleMismatch).on("among_team"));
            }
            uses::lock(tx).await?;
            auth::check_team(tx, team, "among_team").await?;
        }
        Ok(self)
    }
}

pub enum Asked<'a> {
    Ids(&'a [Uuid]),
    /// Ten at most, by name, whoever asks first. Among the people of this team if there is
    /// one.
    Search(&'a str, Option<Uuid>),
    /// With this name, whatever its case and its accents: a file says it.
    Called(&'a str),
}

/// The members, or the teams. Someone who no longer has access is told as archived.
pub async fn find(tx: &mut TenantTx, names: Named, asked: Asked<'_>) -> Result<Vec<LinkedRecord>> {
    let me = tx.context().user_id();
    let (ids, search, team, whole) = match asked {
        Asked::Ids(ids) => (Some(ids), "", None, false),
        Asked::Search(text, team) => (None, text, team, false),
        Asked::Called(name) => (None, name, None, true),
    };
    let from = match names {
        Named::Member => {
            "SELECT m.user_id AS id, m.name, NOT m.active AS archived, p.team_id AS team
             FROM kernel.members m LEFT JOIN kernel.profiles p ON p.id = m.profile_id"
        }
        Named::Team => "SELECT id, name, false AS archived, NULL::uuid AS team FROM kernel.teams",
    };
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id, name, archived FROM ({from}) t
         WHERE CASE WHEN $1::uuid[] IS NOT NULL THEN id = ANY ($1)
                    ELSE NOT archived AND ($3::uuid IS NULL OR team = $3)
                         AND CASE WHEN $5 THEN schemas.plain_label(name) = schemas.plain_label($2)
                             ELSE strpos(schemas.plain_label(name), schemas.plain_label($2)) > 0
                             END END
         ORDER BY (id IS NOT DISTINCT FROM $4::uuid) DESC, lower(name), id
         LIMIT CASE WHEN $1 IS NULL THEN 10 END"
    )))
    .bind(ids)
    .bind(search)
    .bind(team)
    .bind(me)
    .bind(whole)
    .fetch_all(tx.conn())
    .await?)
}

/// Someone that a field does not name yet.
pub async fn check_new(tx: &mut TenantTx, field: &Field, names: Named, id: Uuid) -> Result<()> {
    let found = find(tx, names, Asked::Ids(&[id])).await?.pop();
    match (found, names) {
        (Some(one), _) if !one.archived => {}
        (_, Named::Member) => return Err(Error::invalid(crm_kernel::Reason::UnknownMember)),
        (_, Named::Team) => return Err(Error::invalid(crm_kernel::Reason::UnknownTeam)),
    }
    let Some(team) = field.among_team else {
        return Ok(());
    };
    let within: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM kernel.members m JOIN kernel.profiles p ON p.id = m.profile_id
                        WHERE m.user_id = $1 AND p.team_id = $2)",
    )
    .bind(id)
    .bind(team)
    .fetch_one(tx.conn())
    .await?;
    match within {
        true => Ok(()),
        false => Err(Error::invalid(Reason::NotInTeam)),
    }
}

/// Those of a value that a new record can name: someone may have left, or changed team.
/// `None` without any.
pub async fn still(tx: &mut TenantTx, field: &Field, value: Value) -> Result<Option<Value>> {
    let Some(names) = field.names() else {
        return Ok(None);
    };
    let items = match value {
        Value::Array(items) => items,
        one => vec![one],
    };
    let mut left: Vec<Value> = Vec::new();
    for item in items {
        let id = item.as_str().and_then(|id| Uuid::parse_str(id).ok());
        let Some(id) = id.filter(|_| !left.contains(&item)) else {
            continue;
        };
        match check_new(tx, field, names, id).await {
            Ok(()) => left.push(item),
            Err(Error::Invalid(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(match field.multiple {
        true => (!left.is_empty()).then_some(Value::Array(left)),
        false => left.into_iter().next(),
    })
}

/// Whoever asks, in a filter: for teams, theirs.
pub const ME: &str = "me";

/// What lists call a field that names people, whatever else they have.
pub fn filter_name(field: &str) -> String {
    format!("{EXTENDED}.{field}")
}

/// The filters on such fields among those of a list: each field, and who it must name.
pub fn filters<'a>(
    all: impl IntoIterator<Item = (&'a String, &'a String)>,
) -> Vec<(String, String)> {
    let named = all.into_iter().filter_map(|(name, who)| {
        let field = name.strip_prefix(EXTENDED)?.strip_prefix('.')?;
        Some((field.to_owned(), who.trim().to_owned()))
    });
    named.filter(|(_, who)| !who.is_empty()).collect()
}

/// Those that the records of a table can be filtered by.
pub async fn offered(tx: &mut TenantTx, table: &Table) -> Result<Vec<Column>> {
    let definition = table.definition(tx).await?;
    let fields = definition.iter().flat_map(Definition::active_fields);
    let offered = fields.filter_map(|field| {
        let kind = match field.names()? {
            Named::Member => Kind::Person,
            Named::Team => Kind::Team,
        };
        Some(Column {
            property: Some(field.key.clone()),
            added: Some(field.id),
            ..Column::new(filter_name(&field.key), field.labels.clone(), kind)
        })
    });
    Ok(offered.collect())
}

/// The condition for a row of this table, under this name, to name all these. `true` for none.
pub async fn naming_all(
    tx: &mut TenantTx,
    table: &Table,
    row: &str,
    asked: &[(String, String)],
) -> Result<String> {
    if asked.is_empty() {
        return Ok("true".to_owned());
    }
    let definition = table.definition(tx).await?;
    let mut all = Vec::new();
    for (key, who) in asked {
        let on = |reason: Reason| Error::invalid(reason).on(filter_name(key));
        let mut fields = definition.iter().flat_map(Definition::active_fields);
        let field = fields.find(|field| field.key == *key && field.names().is_some());
        let field = field.ok_or_else(|| on(Reason::UnknownProperty))?;
        // Nothing of what was typed gets there but an id.
        let who = match who.as_str() {
            ME => "ANY ((SELECT kernel.current_people())::uuid[])".to_owned(),
            id => match Uuid::parse_str(id) {
                Ok(id) => format!("'{id}'::uuid"),
                Err(_) => return Err(on(Reason::UnknownRecord)),
            },
        };
        all.push(match field.values_table(table.name) {
            Some(values) => format!(
                "EXISTS (SELECT FROM {values} v WHERE v.parent_id = {row}.id AND v.value = {who})"
            ),
            None => {
                let column = field.column_name.as_deref().unwrap_or_default();
                format!("COALESCE({row}.\"{column}\" = {who}, false)")
            }
        });
    }
    Ok(all.join(" AND "))
}

/// The same values with the ids of the people that they name by their e-mail, as programs
/// and files do. What a link leads to is a list where it can lead to several, even when it
/// stands alone, and the other way round: presets and workflows copy the one in charge there.
pub async fn with_ids(
    tx: &mut TenantTx,
    definition: Option<&Definition>,
    values: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    let mut values = values.clone();
    for field in definition.into_iter().flat_map(Definition::active_fields) {
        if field.field_type != FieldType::Link {
            continue;
        }
        if let Some(value) = values.get_mut(&field.key) {
            *value = match value.take() {
                Value::Array(mut items) if !field.multiple && items.len() == 1 => items.remove(0),
                one @ Value::String(_) if field.multiple => Value::Array(vec![one]),
                other => other,
            };
        }
        if field.names() != Some(Named::Member) {
            continue;
        }
        let items = match values.get_mut(&field.key) {
            Some(Value::Array(items)) => items.iter_mut().collect(),
            Some(value) => vec![value],
            None => continue,
        };
        for item in items {
            let Some(email) = item.as_str().filter(|text| text.contains('@')) else {
                continue;
            };
            let Some(id) = auth::member_with_email(tx, email).await? else {
                let unknown = Error::invalid(crm_kernel::Reason::UnknownMember);
                return Err(unknown.on(format!("extended.{}", field.key)));
            };
            *item = Value::from(id.to_string());
        }
    }
    Ok(values)
}

/// The body of the function that gives the records of an object that are open to whoever
/// asks: those with a field, or a row of a linked table with one, that names them.
pub fn open(object: &Table, tables: &[&Table], properties: &Properties) -> String {
    let own = tables.iter().filter(|table| table.object == object.name);
    let mut found = Vec::new();
    for table in own {
        let Some(root) = properties.root(table) else {
            continue;
        };
        let owner = table.owner.as_ref().map_or("id", |owner| owner.key);
        for field in properties.fields_of(root.schema) {
            let Some(column) = field
                .column_name
                .as_ref()
                .filter(|_| field.names().is_some())
            else {
                continue;
            };
            let name = table.name;
            let (from, value) = match field.values_table(name) {
                Some(values) => (
                    format!("{values} v JOIN {name} t ON t.id = v.parent_id"),
                    "v.value".to_owned(),
                ),
                None => (format!("{name} t"), format!("t.\"{column}\"")),
            };
            found.push(format!(
                "SELECT t.{owner} FROM {from}
 WHERE {value} = ANY ((SELECT kernel.current_people())::uuid[])
   AND (SELECT schemas.opens_record('{}'))",
                field.id
            ));
        }
    }
    match found.is_empty() {
        true => "SELECT NULL::uuid WHERE false".to_owned(),
        false => found.join("\nUNION ALL\n"),
    }
}

/// How many records, archived ones included, name someone in this field: they would all see
/// theirs if it opened them.
pub async fn count(tx: &mut TenantTx, tables: &[&Table], field: &Field) -> Result<i64> {
    let properties = crate::store::properties(tx).await?;
    let mut count = 0;
    for table in tables {
        if let Some(query) = properties.filled(table, field.id) {
            let found: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
                .fetch_one(tx.conn())
                .await?;
            count += found;
        }
    }
    Ok(count)
}

/// The fields of all the records that name members or teams.
pub async fn naming(tx: &mut TenantTx, known: &'static [Table]) -> Result<Vec<Naming>> {
    let properties = crate::store::properties(tx).await?;
    if !properties
        .fields
        .iter()
        .any(|field| field.names().is_some())
    {
        return Ok(Vec::new());
    }
    let records = tx.records().await?;
    let mut all = Vec::new();
    for table in own::tables(tx, known).await? {
        let mut records = records.iter().filter_map(|record| record.in_charge);
        let (Some(root), Some(record)) = (
            properties.root(table),
            records.find(|one| one.table == table.object),
        ) else {
            continue;
        };
        for field in properties.fields_of(root.schema) {
            let (Some(names), Some(column)) = (field.names(), field.column_name.clone()) else {
                continue;
            };
            all.push(Naming {
                field: field.id,
                labels: field.labels.clone(),
                names,
                archived: field.archived_at.is_some(),
                object: record.object,
                records: record.table,
                table: table.name.to_owned(),
                owner: table.owner.as_ref().map(|owner| owner.key),
                place: match Storage::of(field) {
                    Storage::Column => NamingPlace::Column(column),
                    _ => NamingPlace::Rows(field.values_table(table.name).unwrap_or_default()),
                },
                changed: record.changed,
            });
        }
    }
    Ok(all)
}
