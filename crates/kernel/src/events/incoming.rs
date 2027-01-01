//! The messages that other programs send: « commande.creee », from `boutique-paris`.
//! Who sends and what a contract says is for the module that has the services; here is
//! what the journal keeps of a message.
//!
//! What it holds is in a table of its own, and not in the event: nothing changes an
//! event, and a message may be about people. What reacts to the changes made in the CRM
//! is never told of a message.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, TenantTx};

/// Start of the names of these events, and of no other:
/// `incoming.boutique-paris/v1/commande.creee`.
pub const INCOMING: &str = "incoming";
/// One whose kind nobody knows.
const UNKNOWN: &str = "incoming.unknown";

/// The fields that the CRM adds at the top of each message. What a sender writes there is
/// replaced.
pub const FIELDS: [&str; 9] = [
    "_event_id",
    "_external_id",
    "_external_id_full",
    "_integrated_at",
    "_sender",
    "_contract_id",
    "_contract_version",
    "_method",
    "_source",
];

/// Why nothing can be done with a message, that is kept all the same.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "reason", rename_all = "snake_case")]
#[ts(export)]
pub enum IncomingError {
    /// It does not say which method it is, where the service says to look.
    MethodMissing,
    /// The contract has none of this name.
    MethodUnknown { method: String },
    /// It is not what the contract says. Only the first ones, never with their values.
    OffContract { faults: Vec<Fault> },
    /// Too complex to be compared with its contract.
    Unchecked,
    /// The identifier of what it is about is empty, or a part of it.
    IdentifierEmpty,
    /// It is an object, or a list of something else than texts, numbers, yes or no.
    IdentifierNotSimple,
    /// In characters, before it is shortened if it has to be.
    IdentifierTooLong { max: usize },
    /// Another one has the same short form: using it would mix them up.
    IdentifierTaken {
        /// Of the message that had it first.
        event_id: Uuid,
    },
    /// Its script does not work, whatever the message. The place is not always known.
    IdentifierScript {
        line: Option<usize>,
        column: Option<usize>,
    },
    /// Its script does not work with this message.
    IdentifierData,
    /// Its script takes too long, too much memory, or the message is too big for it.
    IdentifierTooHeavy,
}

/// A field that is not as the contract says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, rename = "IncomingFault")]
pub struct Fault {
    /// `client.email`, `lines[0].quantity`. Empty for the whole message.
    pub field: String,
    pub wrong: Wrong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, rename = "IncomingWrong")]
pub enum Wrong {
    Missing,
    Type,
}

/// Which message of which contract, once it is known.
#[derive(Clone, Debug)]
pub struct Known {
    pub version: String,
    pub method: String,
}

/// How the identifier of what a message is about is worked out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Identifying {
    /// In JSLT. It reads the message, with the fields of the CRM.
    pub expression: String,
    /// Only a short form of it is used.
    pub shorten: bool,
    /// It reads something about people, or may do: the identifier is about them too, and
    /// so is its short form.
    pub personal: bool,
}

#[derive(Debug)]
pub struct Message<'a> {
    pub service: Uuid,
    /// Keys that whoever calls checked: small letters, figures and dashes.
    pub sender: &'a str,
    pub contract: &'a str,
    pub known: Option<Known>,
    pub error: Option<IncomingError>,
    /// Worked out afterwards: see `identifiers`.
    pub identifying: Option<Identifying>,
    /// As it was received: an object, in JSON.
    pub content: &'a str,
}

/// Keeps a message, and gives the id of its event.
pub async fn receive(tx: &mut TenantTx, message: &Message<'_>) -> Result<Uuid> {
    let Message {
        service,
        sender,
        contract,
        known,
        error,
        identifying,
        content,
    } = message;
    let source =
        (known.as_ref()).map(|known| format!("{contract}/{}/{}", known.version, known.method));
    let kind = source
        .as_ref()
        .map_or(UNKNOWN.to_owned(), |source| format!("{INCOMING}.{source}"));
    let version = known.as_ref().map(|known| &known.version);
    let method = known.as_ref().map(|known| &known.method);
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO kernel.events (uid, actor, kind, version, tracking_id)
         VALUES ($1, $2, $3, 1, (SELECT last_value FROM kernel.tracking_id_seq))",
    )
    .bind(id)
    .bind(format!("sender:{sender}"))
    .bind(kind)
    .execute(tx.conn())
    .await?;
    // By the database, that keeps each number as it was written.
    sqlx::query(
        "INSERT INTO kernel.incoming (event_id, service_id, sender, contract_id,
                                      contract_version, method, error, identifying,
                                      identify_at, content)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $11, CASE WHEN $11 IS NOT NULL THEN now() END, ($8::jsonb - $9::text[]) || jsonb_build_object(
             '_event_id', $1::uuid,
             '_integrated_at',
                 to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'),
             '_sender', $3::text, '_contract_id', $4::text, '_contract_version', $5::text,
             '_method', $6::text, '_source', $10::text))",
    )
    .bind(id)
    .bind(service)
    .bind(sender)
    .bind(contract)
    .bind(version)
    .bind(method)
    .bind(error.as_ref().map(Json))
    .bind(content)
    .bind(FIELDS.map(str::to_owned).to_vec())
    .bind(source)
    .bind(identifying.as_ref().map(Json))
    .execute(tx.conn())
    .await?;
    sqlx::query(
        "INSERT INTO kernel.incoming_sources (sender, contract_id, contract_version, method)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(sender)
    .bind(contract)
    .bind(version)
    .bind(method)
    .execute(tx.conn())
    .await?;
    Ok(id)
}

/// Whether the database could not read the content itself, such as a number beyond what
/// it counts.
pub fn is_unreadable(error: &Error) -> bool {
    let Error::Database(sqlx::Error::Database(error)) = error else {
        return false;
    };
    error.code().is_some_and(|code| code.starts_with("22"))
}

/// What the journal tells of a message, but what it holds.
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IncomingTold {
    pub service_id: Uuid,
    pub sender: String,
    pub contract_id: String,
    pub contract_version: Option<String>,
    pub method: Option<String>,
    pub error: Option<IncomingError>,
    /// The identifier of what it is about is still to be worked out.
    pub identifying: bool,
    /// That identifier is about people.
    pub identifier_personal: bool,
}

/// What can be asked for among the messages.
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub(super) struct IncomingSource {
    sender: String,
    contract_id: String,
    contract_version: Option<String>,
    method: Option<String>,
}

pub(super) async fn sources(tx: &mut TenantTx) -> Result<Vec<IncomingSource>> {
    Ok(sqlx::query_as(
        "SELECT sender, contract_id, contract_version, method FROM kernel.incoming_sources
         ORDER BY sender, contract_id, contract_version, method",
    )
    .fetch_all(tx.conn())
    .await?)
}

/// What a message holds. None once it is erased.
pub(super) async fn content(tx: &mut TenantTx, event: Uuid) -> Result<Option<Value>> {
    let content: Option<Option<Value>> =
        sqlx::query_scalar("SELECT content FROM kernel.incoming WHERE event_id = $1")
            .bind(event)
            .fetch_optional(tx.conn())
            .await?;
    Ok(content.flatten())
}
