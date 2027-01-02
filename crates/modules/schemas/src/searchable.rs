//! Which fields the search of the whole CRM looks in: none, until whoever changes the fields
//! says so. They say it of those that the CRM supplies here, and of those that they added with
//! the field itself.
//!
//! [`sought`] tells where the values of these fields are, for the module that searches them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use axum::Router;
use axum::extract::State;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::culture::{Labels, Names};
use crm_kernel::http::{Json, Path};
use crm_kernel::records::RecordType;
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, events};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::menus::Locks;
use crate::structure::Properties;
use crate::{Field, FieldType, Reason, Table, WRITE, masked, named, objects, own, store};

/// Full name of the table.
pub const SEARCHABLE: &str = "schemas.searchable_fields";

pub const NAMES: Names = Names::new(
    "Trouvable dans la recherche globale",
    "Found by the global search",
    "Se encuentra en la búsqueda global",
    "In der globalen Suche auffindbar",
    "Trovabile nella ricerca globale",
);

/// The types of the fields that can be: there is nothing to type for the others.
pub const TYPES: [&str; 5] = ["text", "number", "date", "list", "link"];

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all))
        .route("/{table}/{field}", put(change))
}

/// Whether there is something to type that finds a value of this type.
pub fn can_be(field_type: FieldType) -> bool {
    TYPES.contains(&field_type.name())
}

/// Refuses the mark where it says nothing. `target`: the table that has the field.
pub fn check(is_searchable: bool, field_type: FieldType, target: Option<&str>) -> Result<()> {
    if is_searchable && (!can_be(field_type) || crate::business::is_event(target)) {
        return Err(Error::invalid(Reason::RuleMismatch).on("searchable"));
    }
    Ok(())
}

fn is_typed(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Text
            | Kind::Url
            | Kind::Number
            | Kind::Date
            | Kind::Choice(_)
            | Kind::List(_)
            | Kind::Country
            | Kind::Person
            | Kind::Team
            | Kind::Record(_)
    )
}

/// A field that the CRM supplies, and that can be found.
struct Supplied {
    table: &'static str,
    /// The linked table that has it, if it is not the record.
    part: Option<(Names, &'static str)>,
    column: Column,
}

fn supplied(record: &RecordType) -> Result<Vec<Supplied>> {
    let object = record.object;
    let own = record.own().into_iter().map(|key| {
        Ok(Supplied {
            table: object.table,
            part: None,
            column: record.column(key)?,
        })
    });
    let mut all = own.collect::<Result<Vec<_>>>()?;
    for part in object.parts {
        let columns = record.part_columns(part.table).into_iter();
        all.extend(columns.map(|column| Supplied {
            table: part.table,
            part: Some((part.names, part.owner)),
            column,
        }));
    }
    all.retain(|one| is_typed(&one.column.kind));
    Ok(all)
}

/// What the tenant said of those of the CRM: the table and the key of each one.
async fn told(tx: &mut TenantTx) -> Result<HashSet<(String, String)>> {
    let told = sqlx::query_as("SELECT table_name, key FROM schemas.searchable_fields")
        .fetch_all(tx.conn())
        .await?;
    Ok(told.into_iter().collect())
}

/// Every type of record, with all that is linked to it: whether a value is found never depends
/// on who changes it.
async fn every_record(tx: &mut TenantTx) -> Result<std::sync::Arc<[RecordType]>> {
    let looking = events::look_as_them(tx);
    let records = tx.records().await;
    looking.over(tx);
    records
}

/// Where the values of a field that is searched are.
#[derive(Clone, Debug)]
pub struct Sought {
    /// Never changes: « accounts.accounts/name », or the id of a field that the tenant added.
    pub key: String,
    /// Type of the records that are found.
    pub object: &'static str,
    /// Full name of the table of the values, or of the rows that have them.
    pub table: &'static str,
    /// Its column that has the id of the record: « id » for the record itself.
    pub owner: &'static str,
    /// Needed to see it, besides the right to see the record.
    pub read: Permission,
    /// The linked table that has it.
    pub part: Option<Names>,
    pub labels: Labels,
    pub kind: Kind,
    /// How many characters are told of its values, if they are masked.
    pub masked: Option<usize>,
    /// Id of the field, when the tenant added it.
    pub field: Option<Uuid>,
    /// The query for the values of the records whose ids are $1: the id of the record, and the
    /// value as a text. It only changes when the values are somewhere else.
    pub values: String,
}

impl Sought {
    /// Whether whoever asks can know that the field is there.
    pub fn is_seen(&self, tx: &TenantTx) -> bool {
        tx.allows(self.read)
    }
}

/// Whether anything is searched at all. It is asked often.
pub async fn is_any(tx: &mut TenantTx) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM schemas.searchable_fields)
             OR EXISTS (SELECT FROM schemas.fields WHERE searchable)",
    )
    .fetch_one(tx.conn())
    .await?)
}

/// The fields that are searched, whoever asks: see [`Sought::is_seen`] and [`can_see_whole`].
pub async fn sought(tx: &mut TenantTx, known: &'static [Table]) -> Result<Vec<Sought>> {
    if !is_any(tx).await? {
        return Ok(Vec::new());
    }
    let records = every_record(tx).await?;
    let told = told(tx).await?;
    let properties = store::properties(tx).await?;
    let tables = own::tables(tx, known).await?;
    let targets: HashMap<&str, &str> = (records.iter())
        .filter_map(|record| Some((record.object.properties?.target, record.object.name)))
        .collect();
    let mut all = Vec::new();
    for record in records.iter() {
        let object = record.object;
        let read_of = |table: &str| {
            let table = tables.iter().find(|one| one.name == table);
            table.map_or(record.table.read, |table| table.read)
        };
        for one in supplied(record)? {
            let key = one.column.key.as_str();
            if !told.contains(&(one.table.to_owned(), key.to_owned())) {
                continue;
            }
            let owner = one.part.map_or("id", |(_, owner)| owner);
            // Names only come from the code.
            let values = format!(
                "SELECT \"{owner}\", \"{key}\"::text FROM {}
                 WHERE \"{owner}\" = ANY ($1) AND \"{key}\" IS NOT NULL",
                one.table
            );
            all.push(Sought {
                key: format!("{}/{key}", one.table),
                object: object.name,
                table: one.table,
                owner,
                read: read_of(one.table),
                part: one.part.map(|(names, _)| names),
                labels: one.column.labels,
                kind: one.column.kind,
                masked: None,
                field: None,
                values,
            });
        }
        let own = object.properties.map(|one| (one.target, "id", None));
        let parts = object.parts.iter();
        let parts = parts.filter_map(|part| {
            let target = part.properties?.target;
            Some((target, part.owner, Some(part.names)))
        });
        for (target, owner, part) in own.into_iter().chain(parts) {
            let Some(table) = tables.iter().find(|one| one.target == target) else {
                continue;
            };
            let added = Added {
                object: object.name,
                table,
                owner,
                part,
                properties: &properties,
                targets: &targets,
            };
            all.extend(added.sought());
        }
    }
    Ok(all)
}

/// A table that has fields of the tenant.
struct Added<'a> {
    object: &'static str,
    table: &'static Table,
    /// Its column that has the id of the record.
    owner: &'static str,
    part: Option<Names>,
    properties: &'a Properties,
    /// Name of the types of record, by what the schemas call them.
    targets: &'a HashMap<&'a str, &'a str>,
}

impl Added<'_> {
    fn sought(&self) -> Vec<Sought> {
        let mut all = Vec::new();
        if let Some(root) = self.properties.root(self.table) {
            self.within(root.schema, None, &mut all);
        }
        all
    }

    /// Those of a schema, then those of its groups. None that is archived, nor inside something
    /// that is.
    fn within(&self, schema: Uuid, path: Option<&Labels>, all: &mut Vec<Sought>) {
        for field in self.properties.fields_of(schema) {
            if field.archived_at.is_some() {
                continue;
            }
            let labels = match path {
                None => field.labels.clone(),
                Some(group) => inside(group, &field.labels),
            };
            if let Some(nested) = field.nested_schema_id {
                self.within(nested, Some(&labels), all);
                continue;
            }
            if !field.searchable {
                continue;
            }
            let (Some(kind), Some(values)) = (self.kind(field), self.values(field)) else {
                continue;
            };
            all.push(Sought {
                key: field.id.to_string(),
                object: self.object,
                table: self.table.name,
                owner: self.owner,
                read: self.table.read,
                part: self.part,
                labels,
                kind,
                masked: field.shown(),
                field: Some(field.id),
                values,
            });
        }
    }

    fn kind(&self, field: &Field) -> Option<Kind> {
        Some(match field.field_type {
            FieldType::Text => Kind::Text,
            FieldType::Number => Kind::Number,
            FieldType::Date => Kind::Date,
            FieldType::List => Kind::List(field.list.clone()?),
            FieldType::Link => match field.target.as_deref()? {
                named::USER => Kind::Person,
                named::TEAM => Kind::Team,
                target => Kind::Record((*self.targets.get(target)?).to_owned()),
            },
            FieldType::Boolean | FieldType::File | FieldType::Object => return None,
        })
    }

    fn values(&self, field: &Field) -> Option<String> {
        let places = self.properties.places(self.table, field.id);
        let places: Vec<_> = places.iter().map(|place| place.texts()).collect();
        (!places.is_empty()).then(|| {
            format!(
                "SELECT r.\"{0}\", v.value FROM {1} r
                 JOIN ({2}) v (id, value) ON v.id = r.id
                 WHERE r.\"{0}\" = ANY ($1)",
                self.owner,
                self.table.name,
                places.join(" UNION ALL ")
            )
        })
    }
}

/// « Opening hours – Monday ».
fn inside(group: &Labels, field: &Labels) -> Labels {
    let name = |labels: &Labels, language| {
        let first = || labels.iter().next().map(|(_, name)| name.to_owned());
        let name = labels.get(language).map(str::to_owned);
        name.or_else(first).unwrap_or_default()
    };
    Labels::in_each(|language| format!("{} – {}", name(group, language), name(field, language)))
}

/// Among these fields, those whose whole values whoever asks can have.
pub async fn can_see_whole(tx: &mut TenantTx, fields: &[Uuid]) -> Result<HashSet<Uuid>> {
    let mut seen = HashSet::new();
    if fields.is_empty() {
        return Ok(seen);
    }
    for field in store::all_fields(tx).await? {
        if fields.contains(&field.id) && masked::can_see(tx, &field).await? {
            seen.insert(field.id);
        }
    }
    Ok(seen)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum SearchableAction {
    ChangeSearchable,
}

/// A field that the CRM supplies.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct SearchableField {
    searchable: bool,
    /// To say whether it is.
    change: Action<SearchableAction>,
}

impl SearchableField {
    fn new(searchable: bool, lock: Option<&Error>) -> Self {
        Self {
            searchable,
            change: Action::new(SearchableAction::ChangeSearchable, NAMES, lock),
        }
    }
}

/// The fields that the search looks in, or could.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct SearchableFields {
    /// Those that the CRM supplies, by full name of their table, then by key. Those that can
    /// never be found are left out.
    supplied: BTreeMap<String, BTreeMap<String, SearchableField>>,
    /// Ids of those of the tenant that are. Each one is changed as the rest of the field.
    added: BTreeSet<Uuid>,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<SearchableFields>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let locks = Locks::of(&mut tx).await?;
    let told = told(&mut tx).await?;
    let mut all = SearchableFields {
        supplied: BTreeMap::new(),
        added: BTreeSet::new(),
    };
    for record in tx.records().await?.iter() {
        for one in supplied(record)? {
            let is = told.contains(&(one.table.to_owned(), one.column.key.clone()));
            let table = all.supplied.entry(one.table.to_owned()).or_default();
            let field = SearchableField::new(is, locks.fields.as_ref());
            table.insert(one.column.key, field);
        }
    }
    let fields = store::all_fields(&mut tx).await?.into_iter();
    all.added = fields
        .filter(|field| field.searchable)
        .map(|field| field.id)
        .collect();
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct SearchableInput {
    searchable: bool,
}

/// Says whether a field supplied by the CRM is searched.
async fn change(
    State(db): State<Db>,
    ctx: Context,
    Path((table, key)): Path<(String, String)>,
    Json(SearchableInput { searchable }): Json<SearchableInput>,
) -> Result<Json<SearchableField>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let mut is_known = false;
    for record in tx.records().await?.iter() {
        let mut fields = supplied(record)?.into_iter();
        is_known |= fields.any(|one| one.table == table && one.column.key == key);
    }
    if !is_known {
        return Err(Error::NotFound);
    }
    let changed: Option<Uuid> = sqlx::query_scalar(match searchable {
        true => {
            "INSERT INTO schemas.searchable_fields (table_name, key) VALUES ($1, $2)
             ON CONFLICT DO NOTHING RETURNING id"
        }
        false => {
            "DELETE FROM schemas.searchable_fields WHERE table_name = $1 AND key = $2
             RETURNING id"
        }
    })
    .bind(&table)
    .bind(&key)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(id) = changed {
        let event = match searchable {
            true => objects::SEARCHABLE_MARKED,
            false => objects::SEARCHABLE_UNMARKED,
        };
        events::record(&mut tx, event, id).await?;
        tx.commit().await?;
    }
    Ok(Json(SearchableField::new(searchable, None)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_typed_can_be_found() {
        assert!(can_be(FieldType::Text));
        assert!(can_be(FieldType::Link));
        for never in [FieldType::Boolean, FieldType::File, FieldType::Object] {
            assert!(!can_be(never));
            assert!(check(true, never, Some("accounts")).is_err());
            assert!(check(false, never, Some("accounts")).is_ok());
        }
        // Nobody opens an event.
        let event = Some("m_sales.event:signed");
        assert!(check(true, FieldType::Text, event).is_err());
        assert!(check(true, FieldType::Text, Some("accounts")).is_ok());
    }
}
