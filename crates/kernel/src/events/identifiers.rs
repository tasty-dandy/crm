//! The identifier of what a message is about: the order C-1042. A script of the tenant
//! works it out from the message, just after it is kept: whoever sends does not wait for
//! it, and it is done again as long as the CRM is the one that fails.
//!
//! No transaction is open while a script runs.

use std::time::Duration;

use crm_scripts::{Big, Failure, Place};
use serde_json::value::RawValue;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sqlx::types::Json;
use uuid::Uuid;

use super::{CalledOut, Identifying, IncomingError, Message, incoming, reminders};
use crate::{Context, Db, Error, Permission, Result, TenantTx};

/// Characters of an identifier, and of one that is shortened before it is used.
pub const MAX_IDENTIFIER: usize = 200;
pub const MAX_FULL_IDENTIFIER: usize = 2000;
/// Of a short form: the start of a SHA-256, in hexadecimal.
const SHORT: usize = 16;
/// Between the parts of an identifier. It is written otherwise inside each of them: « A »
/// and « BC » never give the same one as « AB » and « C », whatever they hold.
const BETWEEN: &str = "/";

/// Longest time that whoever takes a message keeps it: a script waits for its turn, then
/// runs. After that, someone else takes it.
const TAKEN: Duration = Duration::from_secs(90);
/// Bytes of a message, as the database writes it: with spaces, and each number in full.
pub(super) const MAX_WRITTEN: i32 = 4 * 1024 * 1024;

/// Fields that a script gave before.
const GIVEN: [&str; 2] = ["_external_id", "_external_id_full"];

/// What a message is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identifier {
    /// What is used.
    pub id: String,
    /// What it was before it was shortened, if it was.
    pub full: Option<String>,
}

impl Identifier {
    /// What a message gets from it.
    fn fields(&self) -> Value {
        match &self.full {
            Some(full) => json!({ "_external_id": self.id, "_external_id_full": full }),
            None => json!({ "_external_id": self.id }),
        }
    }
}

/// The CRM could not work it out: it is no fault of the message, nor of the script.
#[derive(Debug, PartialEq, Eq)]
pub struct NotNow;

/// What a message is about, or why nobody knows. No transaction is to be open meanwhile.
/// Without `content`, the message is too big once written out.
pub async fn identify(
    db: &Db,
    tenant: Uuid,
    identifying: &Identifying,
    content: Option<&str>,
) -> std::result::Result<std::result::Result<Identifier, IncomingError>, NotNow> {
    let Some(content) = content else {
        return Ok(Err(IncomingError::IdentifierTooHeavy));
    };
    let shorten = identifying.shorten;
    let content = compact(content);
    let scripts = db.scripts();
    let run = scripts.run(tenant, &identifying.expression, &content);
    Ok(match run.await {
        Ok(result) => read(&result, shorten),
        Err(failure) => Err(told(&failure, shorten).ok_or(NotNow)?),
    })
}

/// What a message would be given to do, with its identifier, or why it would be in error.
/// Nothing of it is kept, and nobody is told. `ctx`: who tries it. No transaction is to be
/// open meanwhile.
pub async fn rehearse(
    db: &Db,
    ctx: &Context,
    message: &Message<'_>,
) -> Result<std::result::Result<Option<String>, IncomingError>> {
    if let Some(error) = &message.error {
        return Ok(Err(error.clone()));
    }
    let held = {
        let mut tx = db.begin(ctx, Permission::Member).await?;
        incoming::held(&mut tx, Uuid::now_v7(), message).await?
    };
    let Some(identifying) = &message.identifying else {
        return Ok(Ok(held));
    };
    let found = identify(db, ctx.tenant_id, identifying, held.as_deref()).await;
    let found = match found.map_err(|NotNow| Error::Unavailable)? {
        Ok(found) => found,
        Err(error) => return Ok(Err(error)),
    };
    let mut tx = db.begin(ctx, Permission::Member).await?;
    if let Some(full) = &found.full
        && let Some(event_id) = taken_by(&mut tx, message.sender, &found.id, full).await?
    {
        return Ok(Err(IncomingError::IdentifierTaken { event_id }));
    }
    let held: String = sqlx::query_scalar("SELECT ($1::jsonb || $2)::text")
        .bind(held)
        .bind(found.fields())
        .fetch_one(tx.conn())
        .await?;
    Ok(Ok(Some(held)))
}

/// Never with the words of the engine: they may quote the message. `None` when the CRM is
/// the one that fails.
fn told(failure: &Failure, shorten: bool) -> Option<IncomingError> {
    let script = |at: Option<Place>| IncomingError::IdentifierScript {
        line: at.map(|at| at.line),
        column: at.map(|at| at.column),
    };
    Some(match failure {
        Failure::Invalid { at, .. } => script(Some(*at)),
        Failure::Script { at, .. } => script(*at),
        Failure::TooBig(Big::Script) => script(None),
        Failure::TooBig(Big::Result) => too_long(shorten),
        Failure::Data { .. } | Failure::Refused(_) => IncomingError::IdentifierData,
        Failure::TooBig(Big::Data)
        | Failure::TooLong
        | Failure::TooMuchMemory
        | Failure::TooManyRecords { .. } => IncomingError::IdentifierTooHeavy,
        Failure::Busy | Failure::Stopped => return None,
    })
}

fn too_long(shorten: bool) -> IncomingError {
    IncomingError::IdentifierTooLong { max: most(shorten) }
}

fn most(shorten: bool) -> usize {
    if shorten {
        MAX_FULL_IDENTIFIER
    } else {
        MAX_IDENTIFIER
    }
}

/// From what the script gave, in JSON.
fn read(result: &str, shorten: bool) -> std::result::Result<Identifier, IncomingError> {
    let full = match result.trim_start().starts_with('[') {
        true => {
            let parts: Vec<&RawValue> =
                serde_json::from_str(result).map_err(|_| IncomingError::IdentifierNotSimple)?;
            let parts: std::result::Result<Vec<_>, _> =
                parts.iter().map(|part| text(part.get())).collect();
            let parts = parts?.into_iter();
            let parts: Vec<_> = parts
                .map(|part| part.replace('~', "~0").replace(BETWEEN, "~1"))
                .collect();
            parts.join(BETWEEN)
        }
        false => text(result)?,
    };
    if full.is_empty() {
        return Err(IncomingError::IdentifierEmpty);
    }
    if full.chars().nth(most(shorten)).is_some() {
        return Err(too_long(shorten));
    }
    Ok(if shorten {
        let print = hex::encode(Sha256::digest(&full));
        Identifier {
            id: print[..SHORT].to_owned(),
            full: Some(full),
        }
    } else {
        Identifier {
            id: full,
            full: None,
        }
    })
}

/// The exact text of a simple value. A whole number keeps each of its figures; the engine
/// only keeps the first 15 or so of any other.
fn text(value: &str) -> std::result::Result<String, IncomingError> {
    let value = value.trim();
    match value.as_bytes().first() {
        None | Some(b'n') => Err(IncomingError::IdentifierEmpty),
        Some(b'{' | b'[') => Err(IncomingError::IdentifierNotSimple),
        Some(b'"') => match serde_json::from_str::<String>(value) {
            Ok(text) if text.trim().is_empty() => Err(IncomingError::IdentifierEmpty),
            // The database keeps no such character.
            Ok(text) if !text.contains('\0') => Ok(text),
            _ => Err(IncomingError::IdentifierNotSimple),
        },
        Some(_) => Ok(value.to_owned()),
    }
}

/// The same JSON without the spaces that the database adds: a message that could be
/// received is never too big for a script because of them.
pub(super) fn compact(json: &str) -> String {
    let mut inside = false;
    let mut escaped = false;
    let mut kept = json.to_owned();
    kept.retain(|c| {
        let keep = inside || !c.is_ascii_whitespace();
        match c {
            '"' if !escaped => inside = !inside,
            _ => {}
        }
        escaped = inside && c == '\\' && !escaped;
        keep
    });
    kept
}

/// Works out the identifier of one message, if one waits for it. Several programs can do
/// it at the same time, and any of them can stop at any time.
pub(super) async fn identify_next(db: &Db, ctx: &Context) -> Result<CalledOut> {
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    // The settings are being replaced, and maybe the whole database: what is worked out
    // now is lost. The end of it is noticed as anything that is saved.
    if reminders::is_paused(&mut tx).await? {
        return Ok(CalledOut::Nothing);
    }
    let Some((event, identifying)) = take(&mut tx).await? else {
        let next = next_in(&mut tx).await?;
        return Ok(next.map_or(CalledOut::Nothing, CalledOut::Within));
    };
    let content = written(&mut tx, event, &GIVEN).await?;
    tx.commit().await?;
    let found = identify(db, ctx.tenant_id, &identifying, content.as_deref()).await;
    let mut tx = db.begin(ctx, Permission::Admin).await?;
    match found {
        Ok(found) => save(&mut tx, event, found).await?,
        Err(NotNow) => put_off(&mut tx, event).await?,
    }
    tx.commit().await?;
    Ok(CalledOut::One)
}

/// The one that waits for the longest time. If nothing comes of it, someone else takes it
/// later.
async fn take(tx: &mut TenantTx) -> Result<Option<(Uuid, Identifying)>> {
    let taken: Option<(Uuid, Json<Identifying>)> = sqlx::query_as(
        "UPDATE kernel.incoming SET identify_at = now() + make_interval(secs => $1)
         WHERE event_id = (SELECT event_id FROM kernel.incoming WHERE identify_at <= now()
                           ORDER BY identify_at, event_id LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING event_id, identifying",
    )
    .bind(TAKEN.as_secs_f64())
    .fetch_optional(tx.conn())
    .await?;
    Ok(taken.map(|(event, Json(identifying))| (event, identifying)))
}

async fn next_in(tx: &mut TenantTx) -> Result<Option<Duration>> {
    let seconds: Option<f64> = sqlx::query_scalar(
        "SELECT extract(epoch FROM min(identify_at) - now())::float8
         FROM kernel.incoming WHERE identify_at IS NOT NULL",
    )
    .fetch_one(tx.conn())
    .await?;
    Ok(seconds.map(|seconds| Duration::try_from_secs_f64(seconds).unwrap_or_default()))
}

/// What a message holds, for a script: each number as it was written, without these
/// fields. `None` if it is too big once written out.
pub(super) async fn written(
    tx: &mut TenantTx,
    event: Uuid,
    without: &[&str],
) -> Result<Option<String>> {
    // What the database cannot even write leaves its transaction as it was.
    let run = async |tx: &mut TenantTx, command: &'static str| {
        sqlx::query(command).execute(tx.conn()).await
    };
    run(tx, "SAVEPOINT written").await?;
    let content = sqlx::query_scalar(
        "SELECT CASE WHEN octet_length(text) <= $2 THEN text END
         FROM (SELECT (content - $3::text[])::text AS text
               FROM kernel.incoming WHERE event_id = $1) AS written",
    )
    .bind(event)
    .bind(MAX_WRITTEN)
    .bind(without)
    .fetch_one(tx.conn())
    .await;
    let content = unless_too_big(content)?;
    if content.is_none() {
        run(tx, "ROLLBACK TO SAVEPOINT written").await?;
    }
    Ok(content)
}

/// Nothing for what is beyond a limit of the database: « program_limit_exceeded ».
pub(super) fn unless_too_big(content: sqlx::Result<Option<String>>) -> Result<Option<String>> {
    match content {
        Err(sqlx::Error::Database(error))
            if error.code().is_some_and(|code| code.starts_with("54")) =>
        {
            Ok(None)
        }
        content => Ok(content?),
    }
}

/// Writes in a message what it is about, or why nobody knows: it is then in error. What
/// was already wrong in it is still what is told.
async fn save(
    tx: &mut TenantTx,
    event: Uuid,
    found: std::result::Result<Identifier, IncomingError>,
) -> Result<()> {
    let (fields, error) = match found {
        Ok(found) => {
            let other = match &found.full {
                Some(full) => other(tx, event, &found.id, full).await?,
                None => None,
            };
            match other {
                None => (found.fields(), None),
                // Without the short one: nothing can take it for the other.
                Some(event_id) => (
                    json!({ "_external_id_full": found.full }),
                    Some(IncomingError::IdentifierTaken { event_id }),
                ),
            }
        }
        Err(error) => (json!({}), Some(error)),
    };
    // Someone else may have done it, if this took too long.
    sqlx::query(
        "UPDATE kernel.incoming
         SET content = content || $2, error = COALESCE(error, $3), identify_at = NULL,
             process_at = CASE WHEN $3 IS NULL THEN process_at END
         WHERE event_id = $1 AND identify_at IS NOT NULL",
    )
    .bind(event)
    .bind(fields)
    .bind(error.map(Json))
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Another message of the same sender, about something else, that already has this short
/// form. Whatever their methods: several of them speak of the same orders.
async fn other(tx: &mut TenantTx, event: Uuid, id: &str, full: &str) -> Result<Option<Uuid>> {
    let sender: Option<String> =
        sqlx::query_scalar("SELECT sender FROM kernel.incoming WHERE event_id = $1")
            .bind(event)
            .fetch_optional(tx.conn())
            .await?;
    // Until the end: of two that come at the same time, the second sees the first.
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('kernel.incoming:' || $1 || ':' || $2, 0))",
    )
    .bind(&sender)
    .bind(id)
    .execute(tx.conn())
    .await?;
    match sender {
        Some(sender) => taken_by(tx, &sender, id, full).await,
        None => Ok(None),
    }
}

async fn taken_by(tx: &mut TenantTx, sender: &str, id: &str, full: &str) -> Result<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT event_id FROM kernel.incoming
         WHERE sender = $1 AND content ->> '_external_id' = $2 AND content ? '_external_id_full'
             AND content ->> '_external_id_full' <> $3
         ORDER BY event_id LIMIT 1",
    )
    .bind(sender)
    .bind(id)
    .bind(full)
    .fetch_optional(tx.conn())
    .await?)
}

/// It is tried again as long as it takes, less and less often.
async fn put_off(tx: &mut TenantTx, event: Uuid) -> Result<()> {
    sqlx::query(
        "UPDATE kernel.incoming SET identify_at = now() +
             LEAST(GREATEST(now() - received_at, interval '5 seconds'), interval '5 minutes')
         WHERE event_id = $1 AND identify_at IS NOT NULL",
    )
    .bind(event)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// The last message of this method that a service received, and that is whole, with what it holds: to try a
/// script on it. The outer `None` when there is none, the inner one as for [`identify`].
pub async fn last_received(
    tx: &mut TenantTx,
    service: Uuid,
    version: Option<&str>,
    method: &str,
) -> Result<Option<(Uuid, Option<String>)>> {
    let last: Option<Uuid> = sqlx::query_scalar(
        "SELECT event_id FROM kernel.incoming i
         WHERE method = $2 AND service_id = $1 AND content IS NOT NULL
             AND NOT EXISTS (SELECT FROM kernel.incoming_retention r
                             WHERE r.event_id = i.event_id AND r.done_at IS NOT NULL)
             AND ($3::text IS NULL OR contract_version = $3)
         ORDER BY received_at DESC, event_id DESC LIMIT 1",
    )
    .bind(service)
    .bind(method)
    .bind(version)
    .fetch_optional(tx.conn())
    .await?;
    match last {
        Some(event) => Ok(Some((event, written(tx, event, &GIVEN).await?))),
        None => Ok(None),
    }
}

/// The methods of which messages were received with this contract.
pub async fn methods_received(tx: &mut TenantTx, contract: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT method FROM kernel.incoming_sources
         WHERE contract_id = $1 AND method IS NOT NULL ORDER BY method",
    )
    .bind(contract)
    .fetch_all(tx.conn())
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(result: &str) -> String {
        read(result, false).unwrap().id
    }

    #[test]
    fn a_simple_value_keeps_its_exact_text() {
        for (result, expected) in [
            (r#""C-1042""#, "C-1042"),
            (r#"" é\n""#, " é\n"),
            ("1042", "1042"),
            ("12345678901234567890.10", "12345678901234567890.10"),
            ("false", "false"),
        ] {
            assert_eq!(id(result), expected);
        }
    }

    #[test]
    fn joined_parts_are_never_mixed_up() {
        assert_eq!(id(r#"["A", "BC"]"#), "A/BC");
        assert_eq!(id(r#"["paris", 1042, true]"#), "paris/1042/true");
        let all = [
            r#"["A", "BC"]"#,
            r#"["AB", "C"]"#,
            r#"["A/B", "C"]"#,
            r#"["A", "B/C"]"#,
            r#"["A", "B", "C"]"#,
            r#"["A~1B", "C"]"#,
            r#"["A~", "1B", "C"]"#,
        ];
        let distinct: std::collections::HashSet<_> = all.iter().map(|all| id(all)).collect();
        assert_eq!(distinct.len(), all.len());
    }

    #[test]
    fn a_short_one_is_always_the_same() {
        let short = read(r#""C-1042""#, true).unwrap();
        // The start of `printf C-1042 | sha256sum`.
        assert_eq!(short.id, "14a9477452361be0");
        assert_eq!(short.full.as_deref(), Some("C-1042"));
    }

    #[test]
    fn what_identifies_nothing_is_refused() {
        use IncomingError::{IdentifierEmpty, IdentifierNotSimple, IdentifierTooLong};
        for empty in [
            "null",
            r#""""#,
            r#""  ""#,
            "[]",
            r#"["A", null]"#,
            r#"["", "A"]"#,
        ] {
            assert_eq!(read(empty, true), Err(IdentifierEmpty), "{empty}");
        }
        for odd in ["{}", r#"[["A"]]"#, r#"["A", {}]"#, r#""\u0000""#] {
            assert_eq!(read(odd, false), Err(IdentifierNotSimple), "{odd}");
        }
        let long = |count| format!("\"{}\"", "é".repeat(count));
        assert!(read(&long(200), false).is_ok());
        assert_eq!(read(&long(201), false), Err(IdentifierTooLong { max: 200 }));
        assert!(read(&long(2000), true).is_ok());
        assert_eq!(
            read(&long(2001), true),
            Err(IdentifierTooLong { max: 2000 })
        );
    }

    #[test]
    fn only_the_crm_is_asked_again() {
        for failure in [Failure::Busy, Failure::Stopped] {
            assert_eq!(told(&failure, false), None);
        }
        let detail = "« claire@norelia.test » n'est pas un nombre".to_owned();
        assert_eq!(
            told(&Failure::Data { detail }, false),
            Some(IncomingError::IdentifierData)
        );
        let heavy = Some(IncomingError::IdentifierTooHeavy);
        assert_eq!(told(&Failure::TooLong, false), heavy);
        assert_eq!(told(&Failure::TooBig(Big::Data), false), heavy);
    }

    #[test]
    fn only_the_spaces_between_go() {
        let written = r#"{"a": [1, 2.50], "b c": "x  \" y\\", "d": " z"}"#;
        assert_eq!(
            compact(written),
            r#"{"a":[1,2.50],"b c":"x  \" y\\","d":" z"}"#
        );
        let value: Value = serde_json::from_str(written).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&compact(written)).unwrap(),
            value
        );
    }
}
