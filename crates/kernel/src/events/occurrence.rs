//! An event with all that is needed to decide, without reading the object
//! again: it may have changed since.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::catalogue::{Catalogue, ObjectType, Part, Properties};
use super::history::{Change, changes_of};
use crate::masks::Masks;
use crate::{Error, Result, TenantTx};

/// An event, as given to a [`super::Listener`].
#[derive(Debug, Clone, Serialize)]
pub struct Occurrence {
    /// Never changes: tells an event already handled.
    pub id: Uuid,
    /// E.g. `account.updated`.
    pub name: String,
    /// E.g. `account`. [`super::BUSINESS`] for an event of the tenant without a record.
    pub object_type: String,
    /// `None` only for such an event.
    pub object_id: Option<Uuid>,
    /// Form of the data. See [`super::EventType::version`].
    pub version: i32,
    pub occurred_at: DateTime<Utc>,
    /// `user:<id>`, `token:<label>`, `system:<listener>`...
    pub actor: String,
    pub operation_id: Uuid,
    /// The one just before about the same object. `None` for the first one, and without
    /// an object.
    pub previous_id: Option<Uuid>,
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
    /// What was given to [`super::remind`], for an event asked for later. The
    /// [`super::SentEvent`] of one that the tenant made.
    pub data: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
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
    entity_id: Option<Uuid>,
    version: i32,
    occurred_at: DateTime<Utc>,
    actor: String,
    operation_id: Uuid,
    previous_id: Option<Uuid>,
    cause_id: Option<Uuid>,
    root_id: Option<Uuid>,
    root_actor: Option<String>,
    #[sqlx(json)]
    related: Vec<Related>,
    payload: Option<Value>,
    /// Last change known then.
    tracking_id: i64,
}

/// Reads an event, and the object as the event left it. `id` is its number.
pub(super) async fn read(tx: &mut TenantTx, catalogue: &Catalogue, id: i64) -> Result<Occurrence> {
    let row: Row = sqlx::query_as(
        "SELECT uid, kind, COALESCE(entity_type, object_type) AS object_type, entity_id, version,
                occurred_at, actor, operation_id, cause_id, root_id, root_actor, related,
                payload, tracking_id,
                -- The events of an older program do not tell it.
                COALESCE(previous_id, (SELECT p.uid FROM kernel.events p
                                       WHERE p.entity_id = e.entity_id AND p.id < e.id
                                       ORDER BY p.id DESC LIMIT 1)) AS previous_id
         FROM kernel.events e WHERE id = $1",
    )
    .bind(id)
    .fetch_one(tx.conn())
    .await?;
    let (state, changed) = match row.entity_id {
        Some(id) => {
            let object = catalogue.object(&row.object_type).ok_or_else(|| {
                Error::Internal(format!("unknown type of object: {}", row.object_type))
            })?;
            let past = Past {
                id,
                until: row.tracking_id,
                at: row.occurred_at,
            };
            past.read(tx, object, row.operation_id).await?
        }
        None => Default::default(),
    };
    Ok(Occurrence {
        id: row.uid,
        name: row.kind,
        object_type: row.object_type,
        object_id: row.entity_id,
        version: row.version,
        occurred_at: row.occurred_at,
        actor: row.actor,
        operation_id: row.operation_id,
        previous_id: row.previous_id,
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
        let own = own.into_iter().next().unwrap_or_default();
        let mut state = Map::new();
        for column in object.all_fields() {
            if let Some(value) = own.get(column.key) {
                state.insert(column.key.to_owned(), value.clone());
            }
        }
        for part in object.parts {
            let rows = self.rows(tx, part.table, part.owner, false).await?;
            let columns = self.properties(tx, &part.properties).await?;
            let rows = rows.iter().map(|row| {
                let mut told = told(row, part);
                if let Some(columns) = &columns {
                    told.insert("extended".to_owned(), extended(row, columns).into());
                }
                Value::from(told)
            });
            state.insert(part.field.to_owned(), rows.collect());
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

        if let Some(columns) = self.properties(tx, &object.properties).await? {
            for (column, key) in &columns {
                let ours = |change: &&Change| {
                    change.table_name == object.table && change.belongs_to(object.id, self.id)
                };
                if changes.iter().filter(ours).any(|c| c.differs(column)) {
                    changed.insert(format!("extended.{key}"));
                }
            }
            state.insert("extended".to_owned(), extended(&own, &columns).into());
        }
        Ok((state, changed.into_iter().collect()))
    }

    /// Keys of the custom properties that there were then, by column.
    async fn properties(
        &self,
        tx: &mut TenantTx,
        properties: &Option<Properties>,
    ) -> Result<Option<HashMap<String, String>>> {
        Ok(match properties {
            Some(properties) => Some((properties.columns)(tx, properties.target, self.at).await?),
            None => None,
        })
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
        let masks = Masks::of(tx).await?;
        rows.into_iter()
            .map(|row| {
                let mut row: Fields = serde_json::from_value(row)?;
                masks.hide(table, &mut row);
                Ok(row)
            })
            .collect()
    }
}

/// The custom properties of a row that have a value.
fn extended(row: &Fields, columns: &HashMap<String, String>) -> Fields {
    let values = columns
        .iter()
        .filter_map(|(column, key)| Some((key.clone(), row.get(column)?.clone())));
    values.filter(|(_, value)| !value.is_null()).collect()
}

fn told(row: &Fields, part: &Part) -> Fields {
    let columns = std::iter::once("id").chain(part.columns.iter().map(|column| column.key));
    columns
        .filter_map(|column| Some((column.to_owned(), row.get(column)?.clone())))
        .collect()
}

impl Change {
    fn either(&self) -> Option<&Value> {
        self.after.as_ref().or(self.before.as_ref())
    }

    pub(super) fn belongs_to(&self, column: &str, id: Uuid) -> bool {
        let found = self.either().and_then(|row| row.get(column)?.as_str());
        found.is_some_and(|found| found == id.to_string())
    }

    pub(super) fn differs(&self, column: &str) -> bool {
        let value = |row: &Option<Value>| {
            let value = row.as_ref().and_then(|row| row.get(column).cloned());
            value.unwrap_or(Value::Null)
        };
        value(&self.before) != value(&self.after)
    }
}
