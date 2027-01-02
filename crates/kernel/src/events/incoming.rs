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

use super::retention::{self, Judged, RetentionTold};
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
    /// It says that it follows a version of the contract that its service does not know.
    VersionUnknown {
        version: String,
        method: Option<String>,
    },
    /// It follows a version that its service does not take any more.
    VersionRemoved {
        version: String,
        method: Option<String>,
    },
    /// It may be of both versions of the contract, and the service says to choose none.
    VersionUnsure { method: String },
    /// It is as neither version of the contract says.
    OffVersions {
        method: String,
        /// The oldest first.
        versions: Vec<OffVersion>,
    },
    /// Asked for again, it is of a method that the service does not expose any more.
    NotExposed { method: String },
    /// Asked for again, its service is not there any more.
    ServiceGone,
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
    /// A step of its transaction could not be done: none of them was.
    Step {
        /// The first one is 1.
        step: usize,
        /// Name in the schemas of the table that it writes in.
        table: String,
        /// Rank in the list that its script gave, if it gave one. The first one is 1.
        row: Option<usize>,
        failure: Box<StepFailure>,
    },
    /// Nothing was done with it before it was anonymised or erased.
    Expired,
}

/// Why a step could not be done. Trying again changes nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "why", rename_all = "snake_case")]
#[ts(export)]
pub enum StepFailure {
    /// Its script does not work, whatever the message. The place is not always known.
    Script {
        line: Option<usize>,
        column: Option<usize>,
    },
    /// Its script does not work with this message.
    Data,
    /// Its script takes too long, too much memory, or it reads or gives too much.
    TooHeavy,
    /// The script gives neither an object nor a list of objects.
    NotRecord,
    TooManyRows {
        max: usize,
    },
    /// The script gives nothing for a field of the key.
    KeyEmpty {
        field: String,
    },
    /// Two rows of the same step have the same key.
    KeyRepeated,
    /// The key finds several records.
    Several,
    /// The key finds none, and the step only changes some.
    Missing,
    /// The record found is archived.
    Archived {
        object: String,
        id: Uuid,
    },
    /// The step that makes the record of its rows gave none.
    NoParent,
    /// The same gave several: nobody knows which one is theirs.
    SeveralParents,
    /// What the script gives is refused, as it would be on the screen.
    Refused {
        field: Option<String>,
        #[ts(type = "{ reason: string } & Record<string, unknown>")]
        refusal: serde_json::Map<String, Value>,
    },
    /// The same, once the message was anonymised or erased: the reason could repeat what it
    /// held.
    Forgotten,
    /// The database cannot keep it.
    Unsaved,
    /// A check of its script stopped it.
    Check {
        /// As whoever wrote the script says it. Missing when they say nothing, and once the
        /// message is erased: it can repeat what it held.
        #[serde(default)]
        message: Option<String>,
        /// It was longer.
        cut: bool,
    },
}

/// What a script of a transaction warns about: it was done even so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StepWarning {
    /// The first one is 1.
    pub step: usize,
    /// Name in the schemas of the table that it writes in.
    pub table: String,
    /// Rank in the list that its script gave, if it is about one. The first one is 1.
    pub row: Option<usize>,
    /// As whoever wrote the script says it. Missing when they say nothing.
    pub message: Option<String>,
    /// It was longer.
    pub cut: bool,
}

/// A record that a step wrote, and those that look like it for a duplicate rule: it may be
/// one of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StepSimilar {
    /// The first one is 1.
    pub step: usize,
    /// Name in the schemas of the table that it writes in.
    pub table: String,
    /// Rank in the list that its script gave, if it gave one. The first one is 1.
    pub row: Option<usize>,
    /// The object of these records.
    pub object: String,
    /// The nearest first.
    pub records: Vec<Uuid>,
}

/// Those of all the steps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StepWarnings {
    pub told: Vec<StepWarning>,
    /// Others, only counted.
    pub more: usize,
    /// Only the first records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<StepSimilar>>", optional)]
    pub similar: Vec<StepSimilar>,
}

impl StepWarnings {
    pub fn is_empty(&self) -> bool {
        self.told.is_empty() && self.more == 0 && self.similar.is_empty()
    }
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
    /// The contract does not have it. Only of what the CRM sends, like the next one.
    Unknown,
    /// It is not one of those that the contract lists.
    Value,
}

/// Why a message is not of this version of the contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OffVersion {
    pub version: String,
    /// It has such a method.
    pub has_method: bool,
    /// Only the first ones, never with their values.
    pub faults: Vec<Fault>,
}

/// How the version of the contract that a message follows was found, when its service takes
/// several.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum VersionFrom {
    /// The message says it.
    Said,
    /// It is the only one that it respects.
    Alone,
    /// It is the only one that describes all its fields.
    Fields,
    /// Nobody can tell: the service says which one to take then.
    Policy,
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
    pub version_from: Option<VersionFrom>,
    pub error: Option<IncomingError>,
    /// Worked out afterwards: see `identifiers`.
    pub identifying: Option<Identifying>,
    /// How long it is kept as it is. `None` if nobody knows yet.
    pub judged: Option<Judged>,
    /// As it was received: an object, in JSON.
    pub content: &'a str,
}

/// What a message holds once it is here: what was sent, with the fields of the CRM. By the
/// database, that keeps each number as it was written. `$1` to `$8`: the event, the sender,
/// the contract, its version, the method, what was sent, the names of these fields, and
/// where it comes from.
macro_rules! held {
    () => {
        "($6::jsonb - $7::text[]) || jsonb_build_object(
             '_event_id', $1::uuid,
             '_integrated_at',
                 to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'),
             '_sender', $2::text, '_contract_id', $3::text, '_contract_version', $4::text,
             '_method', $5::text, '_source', $8::text)"
    };
}

impl Message<'_> {
    fn source(&self) -> Option<String> {
        let known = self.known.as_ref()?;
        let Known { version, method } = known;
        Some(format!("{}/{version}/{method}", self.contract))
    }
}

/// What a message would hold, without keeping anything of it. `None` if it is too big once
/// written out.
pub(super) async fn held(
    tx: &mut TenantTx,
    event: Uuid,
    message: &Message<'_>,
) -> Result<Option<String>> {
    let known = message.known.as_ref();
    let content = sqlx::query_scalar(concat!(
        "SELECT CASE WHEN octet_length(text) <= $9 THEN text END
         FROM (SELECT (",
        held!(),
        ")::text AS text) AS written"
    ))
    .bind(event)
    .bind(message.sender)
    .bind(message.contract)
    .bind(known.map(|known| &known.version))
    .bind(known.map(|known| &known.method))
    .bind(message.content)
    .bind(FIELDS.map(str::to_owned).to_vec())
    .bind(message.source())
    .bind(super::identifiers::MAX_WRITTEN)
    .fetch_one(tx.conn())
    .await;
    super::identifiers::unless_too_big(content)
}

/// Keeps a message, and gives the id of its event.
pub async fn receive(tx: &mut TenantTx, message: &Message<'_>) -> Result<Uuid> {
    let source = message.source();
    let Message {
        service,
        sender,
        contract,
        known,
        version_from,
        error,
        identifying,
        judged,
        content,
    } = message;
    let kind = source
        .as_ref()
        .map_or(UNKNOWN.to_owned(), |source| format!("{INCOMING}.{source}"));
    let version = known.as_ref().map(|known| &known.version);
    let method = known.as_ref().map(|known| &known.method);
    let expected = match (known, error) {
        (Some(known), None) => is_expected(tx, *service, known).await?,
        _ => false,
    };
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
    sqlx::query(concat!(
        "INSERT INTO kernel.incoming (event_id, sender, contract_id, contract_version, method,
                                      service_id, error, identifying, identify_at, process_at,
                                      version_from, retention_rule, content)
         VALUES ($1, $2, $3, $4, $5, $9, $10, $11, CASE WHEN $11 IS NOT NULL THEN now() END,
             CASE WHEN $12 THEN now() END, $13, $14, ",
        held!(),
        ")"
    ))
    .bind(id)
    .bind(sender)
    .bind(contract)
    .bind(version)
    .bind(method)
    .bind(content)
    .bind(FIELDS.map(str::to_owned).to_vec())
    .bind(source)
    .bind(service)
    .bind(error.as_ref().map(Json))
    .bind(identifying.as_ref().map(Json))
    .bind(expected)
    .bind(version_from)
    .bind(judged.as_ref().map_or("", |judged| judged.rule.as_str()))
    .execute(tx.conn())
    .await?;
    if let Some(judged) = judged {
        retention::note(tx, id, judged).await?;
    }
    can_be_asked(tx, sender, contract, known.as_ref()).await?;
    Ok(id)
}

/// Adds such a message to what the journal can be asked for.
pub(super) async fn can_be_asked(
    tx: &mut TenantTx,
    sender: &str,
    contract: &str,
    known: Option<&Known>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO kernel.incoming_sources (sender, contract_id, contract_version, method)
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(sender)
    .bind(contract)
    .bind(known.map(|known| &known.version))
    .bind(known.map(|known| &known.method))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Whether a module has something to do with such messages.
pub(super) async fn is_expected(tx: &mut TenantTx, service: Uuid, known: &Known) -> Result<bool> {
    let settings = tx.settings();
    for module in settings.modules() {
        if module.expects(tx, service, known).await? {
            return Ok(true);
        }
    }
    Ok(false)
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
    /// How that version was found. `null`: there was only one.
    pub version_from: Option<VersionFrom>,
    pub method: Option<String>,
    pub error: Option<IncomingError>,
    /// The identifier of what it is about is still to be worked out.
    pub identifying: bool,
    /// That identifier is about people.
    pub identifier_personal: bool,
    /// What the tenant asked for is still to be done with it.
    pub processing: bool,
    /// It was done.
    pub processed: bool,
    /// A check of a script says something of it, without stopping it.
    pub warned: bool,
    /// Someone gave it up, or what it held was erased before its error was corrected:
    /// nothing will ever be done with it.
    pub abandoned: bool,
    /// It has something about people, or something that its contract does not describe:
    /// what becomes of it, and when.
    pub retention: Option<RetentionTold>,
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

/// What the scripts warned about.
pub(super) async fn warnings(tx: &mut TenantTx, event: Uuid) -> Result<Option<StepWarnings>> {
    let warnings: Option<Option<sqlx::types::Json<StepWarnings>>> =
        sqlx::query_scalar("SELECT warnings FROM kernel.incoming WHERE event_id = $1")
            .bind(event)
            .fetch_optional(tx.conn())
            .await?;
    Ok(warnings.flatten().map(|warnings| warnings.0))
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
