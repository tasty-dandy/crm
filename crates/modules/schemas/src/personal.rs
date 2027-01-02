//! Which fields tell who someone is, in the sense of the GDPR. The code says it of those
//! that the CRM supplies, and nobody takes that away. Whoever changes the fields says it of
//! any other: of those supplied here, and of those added with the field itself.
//!
//! This only tells. What is done about it is up to who asks: see [`Personal`].

use std::collections::{BTreeMap, BTreeSet, HashSet};

use axum::Router;
use axum::extract::State;
use axum::routing::{get, put};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::{Json, Path};
use crm_kernel::people::MEMBER;
use crm_kernel::records::RecordType;
use crm_kernel::structure::{self, Supplied};
use crm_kernel::views::{Column, Kind};
use crm_kernel::{Context, Db, Error, Permission, Result, TenantTx, events};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::menus::Locks;
use crate::{Field, Reason, WRITE, objects, store};

/// Full name of the table.
pub const PERSONAL: &str = "schemas.personal_fields";

pub const NAMES: Names = Names::new(
    "Donnée personnelle (RGPD)",
    "Personal data (GDPR)",
    "Dato personal (RGPD)",
    "Personenbezogene Angabe (DSGVO)",
    "Dato personale (GDPR)",
);

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/", get(all))
        .route("/{table}/{field}", put(change))
}

/// The fields of a tenant that tell who someone is, for any module: it asks about those
/// that it finds, without knowing them beforehand.
#[derive(Debug, Default)]
pub struct Personal {
    /// By table.
    supplied: BTreeMap<String, BTreeSet<String>>,
    added: BTreeSet<Uuid>,
}

impl Personal {
    pub async fn read(tx: &mut TenantTx) -> Result<Self> {
        let known = supplied(tx).await?;
        let told = told(tx).await?;
        let mut all = Self {
            supplied: BTreeMap::new(),
            added: added(&store::all_fields(tx).await?),
        };
        for one in known {
            if one.personal || told.contains(&(one.table.to_owned(), one.key.to_owned())) {
                let table = all.supplied.entry(one.table.to_owned());
                table.or_default().insert(one.key.to_owned());
            }
        }
        Ok(all)
    }

    /// Of a field that the CRM supplies, in the table with this full name.
    pub fn has(&self, table: &str, key: &str) -> bool {
        let fields = self.supplied.get(table);
        fields.is_some_and(|fields| fields.contains(key))
    }

    /// Of anything that a list or a page shows, the names of people and of records included.
    pub fn tells(&self, column: &Column, records: &[RecordType]) -> bool {
        let named = match &column.kind {
            Kind::Group(columns) => columns.iter().any(|one| self.tells(one, records)),
            Kind::Person => MEMBER.iter().any(|(table, key)| self.has(table, key)),
            Kind::Record(object) => {
                let mut records = records.iter().map(|record| record.object);
                let named = records.find(|one| one.name == object);
                named.is_some_and(|one| one.title.iter().any(|key| self.has(one.table, key)))
            }
            _ => false,
        };
        named
            || column.added.is_some_and(|field| self.has_added(field))
            || (column.about.iter()).any(|(table, key)| self.has(table, key))
    }

    /// Of one that the tenant added, itself or through the group that it is in.
    pub fn has_added(&self, field: Uuid) -> bool {
        self.added.contains(&field)
    }
}

/// All those that the CRM supplies, as the diagrams show them, and what is known of the
/// members.
async fn supplied(tx: &mut TenantTx) -> Result<Vec<Supplied>> {
    let records = tx.records().await?;
    let members = MEMBER.map(|(table, key)| Supplied {
        table,
        key,
        personal: true,
    });
    Ok(records
        .iter()
        .flat_map(structure::supplied)
        .chain(members)
        .collect())
}

/// What the tenant said: the table and the key of each one.
pub async fn told(tx: &mut TenantTx) -> Result<HashSet<(String, String)>> {
    let told = sqlx::query_as("SELECT table_name, key FROM schemas.personal_fields")
        .fetch_all(tx.conn())
        .await?;
    Ok(told.into_iter().collect())
}

/// All that is in a group is as personal as the group.
fn added(fields: &[Field]) -> BTreeSet<Uuid> {
    let personal = fields.iter().filter(|field| field.personal);
    personal
        .flat_map(|field| within(fields, field))
        .map(|field| field.id)
        .collect()
}

/// Whether a field tells who someone is, or something inside it does.
pub fn tells(fields: &[Field], field: &Field) -> bool {
    within(fields, field).iter().any(|field| field.personal)
}

/// A field, and those inside it.
fn within<'a>(fields: &'a [Field], field: &'a Field) -> Vec<&'a Field> {
    let mut all = vec![field];
    let mut next = 0;
    while let Some(&one) = all.get(next) {
        next += 1;
        if let Some(group) = one.nested_schema_id {
            all.extend(fields.iter().filter(|inner| inner.schema_id == group));
        }
    }
    all
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
enum PersonalAction {
    ChangePersonal,
}

/// A field that the CRM supplies.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct SuppliedField {
    personal: bool,
    /// To say whether it is.
    change: Action<PersonalAction>,
}

impl SuppliedField {
    /// `told`: the tenant says that it is.
    fn new(field: &Supplied, told: bool, lock: Option<&Error>) -> Self {
        let held = field.personal.then(by_module);
        Self {
            personal: field.personal || told,
            change: Action::new(
                PersonalAction::ChangePersonal,
                NAMES,
                held.as_ref().or(lock),
            ),
        }
    }
}

fn by_module() -> Error {
    Error::conflict(Reason::PersonalByModule)
}

/// Every field, and whether it tells who someone is.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
struct PersonalFields {
    /// Those that the CRM supplies, by full name of their table, then by key.
    supplied: BTreeMap<String, BTreeMap<String, SuppliedField>>,
    /// Ids of those of the tenant that do, themselves or through their group. Each one is
    /// changed as the rest of the field.
    added: BTreeSet<Uuid>,
}

async fn all(State(db): State<Db>, ctx: Context) -> Result<Json<PersonalFields>> {
    let mut tx = db.begin(&ctx, Permission::Member).await?;
    let locks = Locks::of(&mut tx).await?;
    let personal = Personal::read(&mut tx).await?;
    let mut all = PersonalFields {
        supplied: BTreeMap::new(),
        added: BTreeSet::new(),
    };
    for one in supplied(&mut tx).await? {
        let told = personal.has(one.table, one.key);
        let table = all.supplied.entry(one.table.to_owned()).or_default();
        let field = SuppliedField::new(&one, told, locks.fields.as_ref());
        table.insert(one.key.to_owned(), field);
    }
    all.added = personal.added;
    Ok(Json(all))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
struct PersonalInput {
    personal: bool,
}

/// Says whether a field supplied by the CRM tells who someone is.
async fn change(
    State(db): State<Db>,
    ctx: Context,
    Path((table, key)): Path<(String, String)>,
    Json(PersonalInput { personal }): Json<PersonalInput>,
) -> Result<Json<SuppliedField>> {
    let mut tx = db.begin(&ctx, WRITE).await?;
    let known = supplied(&mut tx).await?;
    let mut known = known.iter();
    let field = known.find(|one| one.table == table && one.key == key);
    let field = field.ok_or(Error::NotFound)?;
    if field.personal {
        // It is already, and stays so.
        return match personal {
            true => Ok(Json(SuppliedField::new(field, false, None))),
            false => Err(by_module()),
        };
    }
    let changed: Option<Uuid> = sqlx::query_scalar(match personal {
        true => {
            "INSERT INTO schemas.personal_fields (table_name, key) VALUES ($1, $2)
             ON CONFLICT DO NOTHING RETURNING id"
        }
        false => {
            "DELETE FROM schemas.personal_fields WHERE table_name = $1 AND key = $2 RETURNING id"
        }
    })
    .bind(&table)
    .bind(&key)
    .fetch_optional(tx.conn())
    .await?;
    if let Some(id) = changed {
        let event = match personal {
            true => objects::PERSONAL_MARKED,
            false => objects::PERSONAL_UNMARKED,
        };
        events::record(&mut tx, event, id).await?;
        tx.commit().await?;
    }
    Ok(Json(SuppliedField::new(field, personal, None)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn field(id: u128, schema: u128, group: Option<u128>, personal: bool) -> Field {
        let field = json!({
            "id": Uuid::from_u128(id), "schema_id": Uuid::from_u128(schema), "key": "x",
            "labels": {}, "type": if group.is_some() { "object" } else { "text" },
            "personal": personal, "multiple": false, "required": false, "position": 0,
            "nested_schema_id": group.map(Uuid::from_u128),
        });
        serde_json::from_value(field).unwrap()
    }

    #[test]
    fn a_group_and_what_is_inside_go_together() {
        // A group, in it another one, and in it a field. Beside them, the same with the
        // mark on the last field only.
        let fields = [
            field(1, 10, Some(11), true),
            field(2, 11, Some(12), false),
            field(3, 12, None, false),
            field(4, 10, Some(13), false),
            field(5, 13, None, true),
            field(6, 10, None, false),
        ];
        let ids = [1, 2, 3, 5].map(Uuid::from_u128);
        assert_eq!(added(&fields), BTreeSet::from(ids));
        let emptied: Vec<_> = fields.iter().map(|one| tells(&fields, one)).collect();
        assert_eq!(emptied, [true, false, false, true, true, false]);
    }

    #[test]
    fn what_the_code_says_cannot_be_taken_away() {
        let field = |personal| Supplied {
            table: "contacts.contacts",
            key: "last_name",
            personal,
        };
        let off = |field: &SuppliedField| {
            let off = field.change.off.as_ref();
            off.map(|off| off["reason"].clone())
        };
        // Even if the tenant had said it before.
        for told in [true, false] {
            let held = SuppliedField::new(&field(true), told, None);
            assert!(held.personal);
            assert_eq!(off(&held), Some(Value::from("personal_by_module")));
        }
        // Once the code does not say it any more, what the tenant said stays.
        let own = SuppliedField::new(&field(false), true, None);
        assert!(own.personal);
        assert_eq!(off(&own), None);
        assert!(!SuppliedField::new(&field(false), false, None).personal);
    }
}
