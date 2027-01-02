//! The events that a tenant makes: « Installation demandée ». Their settings and the
//! checks of their values are in the module of the schemas; here is what the journal
//! keeps of one that is sent, readable even once its settings are gone.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use uuid::Uuid;

use super::lock_object;
use crate::culture::Labels;
use crate::{Error, Reason, Result, TenantTx};

/// Start of the names of these events, and of no other: `event.installation_requested`.
pub const BUSINESS: &str = "event";

/// All that such an event holds, in the words of the day when it was sent. Nobody can
/// change it afterwards.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SentEvent {
    pub labels: Labels,
    /// The module that has the event.
    pub module: ModuleTold,
    /// The one with what sent it.
    pub sent_by: ModuleTold,
    /// Every field that it had then, in order, even empty.
    pub fields: Vec<SentField>,
    /// By key of field. Those without a value are not there.
    pub values: Map<String, Value>,
    /// Whether the history of its record tells what it holds, and not only that it was sent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub shown: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModuleTold {
    pub key: String,
    pub labels: Labels,
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SentField {
    pub key: String,
    pub labels: Labels,
    /// Type of the field: `date`, for instance.
    #[serde(rename = "type")]
    pub kind: String,
    /// Names of the values of a list that were chosen.
    pub chosen: Vec<Labels>,
}

/// Whether what someone asks for once was sent already: `id` is the one that they gave to
/// the event. The same one asked for at the same time waits for the end of the transaction.
/// Refuses the id of anything else.
pub async fn is_sent(
    tx: &mut TenantTx,
    id: Uuid,
    key: &str,
    record: Option<(&str, Uuid)>,
) -> Result<bool> {
    lock_object(tx, id).await?;
    let same: Option<bool> = sqlx::query_scalar(
        "SELECT kind = $2 AND entity_id IS NOT DISTINCT FROM $3
                AND entity_type IS NOT DISTINCT FROM $4 AND actor = kernel.current_actor()
         FROM kernel.events WHERE uid = $1",
    )
    .bind(id)
    .bind(format!("{BUSINESS}.{key}"))
    .bind(record.map(|(_, id)| id))
    .bind(record.map(|(object, _)| object))
    .fetch_optional(tx.conn())
    .await?;
    match same {
        Some(false) => Err(Error::conflict(Reason::RecordChanged)),
        found => Ok(found.is_some()),
    }
}

/// Records an event of the tenant, that whoever calls has checked: `key` is that of
/// the event, and `record` the one that it is about, with its type. `id`: its own, that
/// no other has.
pub async fn send(
    tx: &mut TenantTx,
    id: Uuid,
    key: &str,
    record: Option<(&str, Uuid)>,
    content: &SentEvent,
) -> Result<()> {
    if let Some((_, id)) = record {
        lock_object(tx, id).await?;
    }
    let content = serde_json::to_value(content).map_err(Error::from)?;
    // Nothing else has to change: it is a fact by itself.
    sqlx::query(
        "INSERT INTO kernel.events (uid, actor, kind, entity_id, entity_type, version, payload,
                                    tracking_id, cause_id, root_id, depth, root_actor)
         SELECT $5, kernel.current_actor(), $1, $2, $3, 1, $4,
                (SELECT last_value FROM kernel.tracking_id_seq),
                c.uid, COALESCE(c.root_id, c.uid), COALESCE(c.depth + 1, 0),
                COALESCE(c.root_actor, c.actor)
         FROM (SELECT) one LEFT JOIN kernel.events c ON c.uid = kernel.current_cause()",
    )
    .bind(format!("{BUSINESS}.{key}"))
    .bind(record.map(|(_, id)| id))
    .bind(record.map(|(object, _)| object))
    .bind(content)
    .bind(id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// One that was sent, as the journal has it for good.
#[derive(Clone, Debug)]
pub struct Sent {
    pub id: Uuid,
    /// That of the event: `installation_requested`.
    pub key: String,
    /// The record that it was sent from: its type, and its id.
    pub record: Option<(String, Uuid)>,
    /// By key of field, as they were then.
    pub values: Map<String, Value>,
}

/// Reads one again. `None` if the journal here does not have it: a copy of a tenant takes
/// its records, and nothing of what happened to them.
pub async fn sent(tx: &mut TenantTx, id: Uuid) -> Result<Option<Sent>> {
    type Row = (String, Option<String>, Option<Uuid>, Option<Value>);
    let found: Option<Row> = sqlx::query_as(
        "SELECT kind, entity_type, entity_id, payload -> 'values' FROM kernel.events
         WHERE uid = $1",
    )
    .bind(id)
    .fetch_optional(tx.conn())
    .await?;
    let sent = found.and_then(|(kind, object, record, values)| {
        let key = kind.strip_prefix(BUSINESS)?.strip_prefix('.')?;
        Some(Sent {
            id,
            key: key.to_owned(),
            record: object.zip(record),
            values: match values {
                Some(Value::Object(values)) => values,
                _ => Map::new(),
            },
        })
    });
    Ok(sent)
}
