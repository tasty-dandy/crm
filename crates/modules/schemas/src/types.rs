//! Lists of types that each tenant makes its own: what an address is used
//! for, where a phone rings... Everyone who sees the records reads them, only
//! administrators change them.
//!
//! A module that wants one adds it to `schemas.lists` in a migration, with its
//! first values, declares its [`TypeList`] with its events
//! ([`type_events!`](crate::type_events)) and its [`TypeList::object`], nests its
//! routes, and calls [`TypeList::check`] before using a type.

use std::collections::HashMap;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::culture::{self, Labels, Names};
use crm_kernel::events::{Column, EventType, ObjectType};
use crm_kernel::http::{Json, Path};
use crm_kernel::{
    Context, Db, Error, Held, Kept, Permission, Reason as Common, Removal, Result, SettingsState,
    TenantTx, events, quoted,
};
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use sqlx::types::Json as Jsonb;
use ts_rs::TS;
use uuid::Uuid;

use crate::Reason;
use crate::lists::{VALUES, values_of};

/// The events of a list, in the order of [`What`]. Made by
/// [`type_events!`](crate::type_events).
pub type TypeEvents = [EventType; 6];

/// The events of a [`TypeList`], from the name of its types:
/// `type_events!("address_type")`.
#[macro_export]
macro_rules! type_events {
    ($object:literal) => {{
        use crm_kernel::events::{EventType, names};
        [
            EventType::declared(concat!($object, ".added"), names::CREATED, &[]),
            EventType::declared(concat!($object, ".renamed"), names::RENAMED, &[]),
            EventType::declared(concat!($object, ".reordered"), names::REORDERED, &[]),
            EventType::declared(concat!($object, ".archived"), names::ARCHIVED, &[]),
            EventType::declared(concat!($object, ".restored"), names::RESTORED, &[]),
            EventType::declared(concat!($object, ".deleted"), names::DELETED, &[]),
        ]
    }};
}

#[derive(Clone, Copy)]
enum What {
    Added,
    Renamed,
    Reordered,
    Archived,
    Restored,
    Deleted,
}

/// Only made of literals: they go in the queries.
pub struct TypeList {
    /// Its key in `schemas.lists`, e.g. `accounts.address_types`.
    pub list: &'static str,
    /// Full name of the table whose column `kind` holds the key of a type.
    pub used_by: &'static str,
    pub events: TypeEvents,
    /// Needed to read the list.
    pub read: Permission,
}

type List = Extension<&'static TypeList>;

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct RecordType {
    id: Uuid,
    /// The `kind` of what has this type. Never changes.
    key: String,
    #[sqlx(json)]
    labels: Labels,
    position: i32,
    archived_at: Option<DateTime<Utc>>,
    /// Something has it: it can only be archived.
    used: bool,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecordTypeInput {
    labels: Labels,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    types: Vec<Uuid>,
}

/// What events tell of a type.
const FIELDS: &[Column] = &[
    Column {
        key: "key",
        names: Names::new("Clé", "Key", "Clave", "Schlüssel", "Chiave"),
    },
    Column {
        key: "labels",
        names: Names::new("Nom", "Name", "Nombre", "Name", "Nome"),
    },
    Column {
        key: "position",
        names: Names::new("Rang", "Position", "Posición", "Position", "Posizione"),
    },
];

impl TypeList {
    /// What its events are about. `name` starts their names.
    pub const fn object(&'static self, name: &'static str, names: Names) -> ObjectType {
        ObjectType {
            name,
            names,
            table: VALUES,
            list: Some(self.list),
            id: "id",
            title: &["labels"],
            links: &[],
            fields: FIELDS,
            archivable: true,
            parts: &[],
            properties: None,
            events: &self.events,
        }
    }

    pub fn routes(&'static self) -> Router<Db> {
        Router::new()
            .route("/", get(list).post(add))
            .route("/uses", get(uses))
            .route("/order", put(reorder))
            .route("/{id}", put(rename).delete(delete))
            .route("/{id}/archive", post(archive))
            .route("/{id}/restore", post(restore))
            .layer(Extension(self))
    }

    /// The types that go away with a change of the settings. `owner` is the
    /// column of what has a type that leads to its record.
    pub fn removals(
        &self,
        owner: &str,
        before: &SettingsState,
        after: &SettingsState,
    ) -> Vec<Removal> {
        let new = values_of(after, self.list);
        let used_by = self.used_by;
        // A new type with the same key takes over from the former one.
        let gone = values_of(before, self.list).into_iter();
        let gone = gone.filter(|old| !new.iter().any(|new| new["key"] == old["key"]));
        gone.filter_map(|row| {
            let key = quoted(row["key"].as_str()?);
            let removal = Removal::new(&row, Held::Part)?
                .used(format!(
                    "SELECT count(DISTINCT {owner}) FROM {used_by} WHERE kind = {key}"
                ))
                .erase(format!("DELETE FROM {used_by} WHERE kind = {key};"));
            Some(removal.keeping(vec![Kept::archived(VALUES, row)]))
        })
        .collect()
    }

    /// Checks that something can get this type, which cannot go until the end
    /// of the transaction. `current` is the one it has: accepted even archived.
    pub async fn check(&self, tx: &mut TenantTx, key: &str, current: Option<&str>) -> Result<()> {
        let archived: Option<bool> = sqlx::query_scalar(
            "SELECT archived_at IS NOT NULL FROM schemas.list_values
             WHERE list = $1 AND key = $2 FOR SHARE",
        )
        .bind(self.list)
        .bind(key)
        .fetch_optional(tx.conn())
        .await?;
        match archived {
            Some(false) => Ok(()),
            Some(true) if current == Some(key) => Ok(()),
            Some(true) => Err(Error::invalid(Reason::TypeArchived).on("kind")),
            None => Err(Error::invalid(Reason::UnknownType).on("kind")),
        }
    }

    /// Place of each type in the list, by key.
    pub async fn positions(&self, tx: &mut TenantTx) -> Result<HashMap<String, i32>> {
        let rows: Vec<(String, i32)> =
            sqlx::query_as("SELECT key, position FROM schemas.list_values WHERE list = $1")
                .bind(self.list)
                .fetch_all(tx.conn())
                .await?;
        Ok(rows.into_iter().collect())
    }

    async fn all(&self, tx: &mut TenantTx) -> Result<Vec<RecordType>> {
        let used_by = self.used_by;
        Ok(sqlx::query_as(AssertSqlSafe(format!(
            "SELECT t.id, t.key, t.labels, t.position, t.archived_at,
                    EXISTS (SELECT FROM {used_by} u WHERE u.kind = t.key) AS used
             FROM schemas.list_values t WHERE t.list = $1 ORDER BY t.position, t.id"
        )))
        .bind(self.list)
        .fetch_all(tx.conn())
        .await?)
    }

    /// The list, that nobody else changes until the end of the transaction.
    async fn all_locked(&self, tx: &mut TenantTx) -> Result<Vec<RecordType>> {
        // Never empty: there is always an active type.
        sqlx::query("SELECT FROM schemas.list_values WHERE list = $1 ORDER BY id FOR UPDATE")
            .bind(self.list)
            .execute(tx.conn())
            .await?;
        self.all(tx).await
    }

    async fn check_labels(
        &self,
        tx: &mut TenantTx,
        labels: &Labels,
        except: Option<Uuid>,
    ) -> Result<()> {
        let taken: Option<(String, String, bool)> = sqlx::query_as(
            "SELECT language, theirs.value, archived_at IS NOT NULL
             FROM schemas.list_values, jsonb_each_text(labels) theirs (language, value)
             JOIN jsonb_each_text($2) ours (language, value) USING (language)
             WHERE id IS DISTINCT FROM $1 AND list = $3
                 AND schemas.plain_label(theirs.value) = schemas.plain_label(ours.value)
             LIMIT 1",
        )
        .bind(except)
        .bind(Jsonb(labels))
        .bind(self.list)
        .fetch_optional(tx.conn())
        .await?;
        match taken {
            None => Ok(()),
            Some((language, name, archived)) => {
                let reason = Reason::TypeExists { name, archived };
                Err(Error::conflict(reason).on(format!("labels.{language}")))
            }
        }
    }

    async fn record(&self, tx: &mut TenantTx, what: What, id: Uuid) -> Result<()> {
        events::record(tx, self.events[what as usize], id).await
    }
}

fn find(types: &[RecordType], id: Uuid) -> Result<&RecordType> {
    types.iter().find(|t| t.id == id).ok_or(Error::NotFound)
}

fn check_not_last(types: &[RecordType], id: Uuid) -> Result<()> {
    if types.iter().any(|t| t.archived_at.is_none() && t.id != id) {
        return Ok(());
    }
    Err(Error::conflict(Reason::LastType))
}

async fn list(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
) -> Result<Json<Vec<RecordType>>> {
    let mut tx = db.begin(&ctx, list.read).await?;
    Ok(Json(list.all(&mut tx).await?))
}

/// How many times each type is used, by id.
async fn uses(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
) -> Result<Json<HashMap<Uuid, i64>>> {
    let mut tx = db.begin(&ctx, list.read).await?;
    let counts: Vec<(Uuid, i64)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT t.id, count(*) FROM schemas.list_values t JOIN {} u ON u.kind = t.key
         WHERE t.list = $1 GROUP BY t.id",
        list.used_by
    )))
    .bind(list.list)
    .fetch_all(tx.conn())
    .await?;
    Ok(Json(counts.into_iter().collect()))
}

async fn add(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Json(input): Json<RecordTypeInput>,
) -> Result<(StatusCode, Json<Vec<RecordType>>)> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    let types = list.all_locked(&mut tx).await?;
    list.check_labels(&mut tx, &labels, None).await?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO schemas.list_values (id, list, key, labels, position)
         VALUES ($1, $2, schemas.new_key($2, $3), $4, $5)",
    )
    .bind(id)
    .bind(list.list)
    .bind(labels.get(language))
    .bind(Jsonb(&labels))
    .bind(types.iter().map(|t| t.position + 1).max().unwrap_or(0))
    .execute(tx.conn())
    .await?;
    list.record(&mut tx, What::Added, id).await?;
    let types = list.all(&mut tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(types)))
}

async fn rename(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Path(id): Path<Uuid>,
    Json(input): Json<RecordTypeInput>,
) -> Result<Json<Vec<RecordType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let language = culture::reference(&mut tx).await?.language();
    let labels = input.labels.validated("labels", language)?;
    find(&list.all_locked(&mut tx).await?, id)?;
    list.check_labels(&mut tx, &labels, Some(id)).await?;
    sqlx::query("UPDATE schemas.list_values SET labels = $2 WHERE id = $1")
        .bind(id)
        .bind(Jsonb(labels))
        .execute(tx.conn())
        .await?;
    list.record(&mut tx, What::Renamed, id).await?;
    let types = list.all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}

/// Puts the active types in the given order.
async fn reorder(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Json(order): Json<Order>,
) -> Result<Json<Vec<RecordType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let types = list.all_locked(&mut tx).await?;
    let active = types.iter().filter(|t| t.archived_at.is_none());
    let mut expected: Vec<Uuid> = active.map(|t| t.id).collect();
    let mut given = order.types.clone();
    expected.sort();
    given.sort();
    if given != expected {
        return Err(Error::conflict(Common::ListChanged));
    }
    sqlx::query(
        "UPDATE schemas.list_values t SET position = o.position::int - 1
         FROM unnest($1::uuid[]) WITH ORDINALITY o (id, position)
         WHERE t.id = o.id AND t.position <> o.position - 1",
    )
    .bind(&order.types)
    .execute(tx.conn())
    .await?;
    let types = list.all(&mut tx).await?;
    if let Some(first) = types.first() {
        list.record(&mut tx, What::Reordered, first.id).await?;
    }
    tx.commit().await?;
    Ok(Json(types))
}

/// Deletes a type that nothing has.
async fn delete(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RecordType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    // Read after the lock: nobody can use the type from now on.
    let types = list.all_locked(&mut tx).await?;
    if find(&types, id)?.used {
        return Err(Error::conflict(Reason::TypeUsed));
    }
    check_not_last(&types, id)?;
    sqlx::query("DELETE FROM schemas.list_values WHERE id = $1")
        .bind(id)
        .execute(tx.conn())
        .await?;
    list.record(&mut tx, What::Deleted, id).await?;
    let types = list.all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}

async fn archive(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RecordType>>> {
    set_archived(db, list, ctx, id, true).await
}

async fn restore(
    State(db): State<Db>,
    Extension(list): List,
    ctx: Context,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<RecordType>>> {
    set_archived(db, list, ctx, id, false).await
}

async fn set_archived(
    db: Db,
    list: &TypeList,
    ctx: Context,
    id: Uuid,
    archived: bool,
) -> Result<Json<Vec<RecordType>>> {
    let mut tx = db.begin(&ctx, Permission::Admin).await?;
    let types = list.all_locked(&mut tx).await?;
    if find(&types, id)?.archived_at.is_some() != archived {
        if archived {
            check_not_last(&types, id)?;
        }
        sqlx::query(
            "UPDATE schemas.list_values SET archived_at = CASE WHEN $2 THEN now() END
             WHERE id = $1",
        )
        .bind(id)
        .bind(archived)
        .execute(tx.conn())
        .await?;
        let what = if archived {
            What::Archived
        } else {
            What::Restored
        };
        list.record(&mut tx, what, id).await?;
    }
    let types = list.all(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(types))
}
