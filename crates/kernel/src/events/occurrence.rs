//! An event with all that is needed to decide, without reading the object
//! again: it may have changed since.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::catalogue::{Catalogue, ObjectType, Part};
use super::history::{Change, changes_of};
use crate::{Error, Result, TenantTx};

/// An event, as given to a [`super::Listener`].
#[derive(Debug, Clone)]
pub struct Occurrence {
    /// Never changes: tells an event already handled.
    pub id: Uuid,
    /// E.g. `account.updated`.
    pub name: String,
    /// E.g. `account`.
    pub object_type: String,
    pub object_id: Uuid,
    /// Form of the data. See [`super::EventType::version`].
    pub version: i32,
    pub occurred_at: DateTime<Utc>,
    /// `user:<id>`, `token:<label>`, `system:<listener>`...
    pub actor: String,
    pub operation_id: Uuid,
    /// The event whose handling led to this one, if any.
    pub cause_id: Option<Uuid>,
    /// The first of the chain, and who was at the origin.
    pub root_id: Option<Uuid>,
    pub root_actor: Option<String>,
    /// The object after the change, custom properties under `extended`. As it
    /// was before, if it no longer exists.
    pub state: Map<String, Value>,
    /// Fields that the operation changed, e.g. `name`, `addresses` or
    /// `extended.size`.
    pub changed: Vec<String>,
    /// The other objects concerned.
    pub related: Vec<Related>,
    /// What was given to [`super::remind`], for an event asked for later.
    pub data: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Related {
    #[serde(rename = "type")]
    pub object_type: String,
    pub id: Uuid,
}

#[derive(sqlx::FromRow)]
struct Row {
    uid: Uuid,
    kind: String,
    object_type: String,
    entity_id: Uuid,
    version: i32,
    occurred_at: DateTime<Utc>,
    actor: String,
    operation_id: Uuid,
    cause_id: Option<Uuid>,
    root_id: Option<Uuid>,
    root_actor: Option<String>,
    #[sqlx(json)]
    related: Vec<Related>,
    payload: Option<Value>,
    /// Last change known then.
    until: Option<i64>,
}

/// Reads an event, and the object as the event left it. `id` is its number.
pub(super) async fn read(tx: &mut TenantTx, catalogue: &Catalogue, id: i64) -> Result<Occurrence> {
    let row: Row = sqlx::query_as(
        "SELECT uid, kind, object_type, entity_id, version, occurred_at, actor, operation_id,
                cause_id, root_id, root_actor, related, payload,
                -- The former events do not have it.
                COALESCE(tracking_id, (SELECT max(t.id) FROM kernel.tracking t
                                       WHERE t.operation_id = e.operation_id)) AS until
         FROM kernel.events e WHERE id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let object = catalogue
        .object(&row.object_type)
        .ok_or_else(|| Error::Internal(format!("unknown type of object: {}", row.object_type)))?;
    let past = Past {
        id: row.entity_id,
        until: row.until.unwrap_or(0),
        at: row.occurred_at,
    };
    let (state, changed) = past.read(tx, object, row.operation_id).await?;
    Ok(Occurrence {
        id: row.uid,
        name: row.kind,
        object_type: row.object_type,
        object_id: row.entity_id,
        version: row.version,
        occurred_at: row.occurred_at,
        actor: row.actor,
        operation_id: row.operation_id,
        cause_id: row.cause_id,
        root_id: row.root_id,
        root_actor: row.root_actor,
        state,
        changed,
        related: row.related,
        data: row.payload,
    })
}

/// An object as some change left it.
struct Past {
    id: Uuid,
    until: i64,
    at: DateTime<Utc>,
}

type Fields = Map<String, Value>;

impl Past {
    async fn read(
        &self,
        tx: &mut TenantTx,
        object: &'static ObjectType,
        operation: Uuid,
    ) -> Result<(Fields, Vec<String>)> {
        let own = self.rows(tx, object.table, object.id, true).await?;
        let mut state = Map::new();
        if let Some(mut row) = own.into_iter().next() {
            for column in object.all_fields() {
                if let Some(value) = row.remove(column.key) {
                    state.insert(column.key.to_owned(), value);
                }
            }
        }
        for part in object.parts {
            let rows = self.rows(tx, part.table, part.owner, false).await?;
            let rows = rows.iter().map(|row| told(row, part)).collect();
            state.insert(part.field.to_owned(), rows);
        }

        let changes = changes_of(tx, &[operation]).await?;
        let mut changed = BTreeSet::new();
        for change in &changes {
            if change.table_name == object.table && change.belongs_to(object.id, self.id) {
                let fields = object.all_fields().map(|column| column.key);
                changed.extend(fields.filter(|key| change.differs(key)).map(str::to_owned));
            }
            for part in object.parts {
                if change.table_name == part.table && change.belongs_to(part.owner, self.id) {
                    changed.insert(part.field.to_owned());
                }
            }
        }

        if let Some(properties) = &object.properties {
            let keys = (properties.keys)(tx, properties.target, self.at).await?;
            let key = |row: &Value| -> Option<&String> {
                keys.get(&Uuid::parse_str(row.get("field_id")?.as_str()?).ok()?)
            };
            let rows = self
                .rows(tx, properties.values, properties.owner, false)
                .await?;
            let extended: Map<String, Value> = rows
                .into_iter()
                .filter_map(|mut row| {
                    let value = row.remove("value")?;
                    Some((key(&Value::Object(row))?.clone(), value))
                })
                .collect();
            state.insert("extended".to_owned(), extended.into());
            for change in changes {
                if change.table_name == properties.values
                    && change.belongs_to(properties.owner, self.id)
                    && let Some(key) = change.either().and_then(key)
                {
                    changed.insert(format!("extended.{key}"));
                }
            }
        }
        Ok((state, changed.into_iter().collect()))
    }

    /// Rows of a tracked table whose column holds the id of the object, sorted
    /// by id. With `last`, a row deleted is given as it was.
    async fn rows(
        &self,
        tx: &mut TenantTx,
        table: &'static str,
        column: &'static str,
        last: bool,
    ) -> Result<Vec<Fields>> {
        // The index is not the same.
        let filter = if column == "id" {
            "h.row_id = $1::uuid".to_owned()
        } else {
            format!("h.data ->> '{column}' = $1")
        };
        // `table` and `column` only come from literals in the code.
        let rows: Vec<Value> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT data FROM (
                 SELECT DISTINCT ON (h.row_id) h.row_id, h.data, t.action
                 FROM {table}_history h JOIN kernel.tracking t ON t.id = h.tracking_id
                 WHERE {filter} AND h.tracking_id <= $2
                 ORDER BY h.row_id, h.tracking_id DESC
             ) latest WHERE $3 OR action <> 'delete' ORDER BY row_id"
        )))
        .bind(self.id.to_string())
        .bind(self.until)
        .bind(last)
        .fetch_all(tx.conn())
        .await?;
        rows.into_iter()
            .map(|row| Ok(serde_json::from_value(row)?))
            .collect()
    }
}

fn told(row: &Fields, part: &Part) -> Value {
    let columns = std::iter::once("id").chain(part.columns.iter().copied());
    columns
        .filter_map(|column| Some((column.to_owned(), row.get(column)?.clone())))
        .collect::<Fields>()
        .into()
}

impl Change {
    fn either(&self) -> Option<&Value> {
        self.after.as_ref().or(self.before.as_ref())
    }

    fn belongs_to(&self, column: &str, id: Uuid) -> bool {
        let found = self.either().and_then(|row| row.get(column)?.as_str());
        found.is_some_and(|found| found == id.to_string())
    }

    fn differs(&self, column: &str) -> bool {
        let value = |row: &Option<Value>| {
            let value = row.as_ref().and_then(|row| row.get(column).cloned());
            value.unwrap_or(Value::Null)
        };
        value(&self.before) != value(&self.after)
    }
}
