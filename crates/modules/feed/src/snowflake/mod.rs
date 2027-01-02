//! The data for reports, sent to the Snowflake account of the company each night. What goes is
//! what the administrators chose for the programs, with the same names. All of it goes each
//! time, in place of what was there: what was deleted here, or someone anonymised, is gone
//! there too.
//!
//! Nobody's rights are applied: as for a key, whoever reads there sees everything that was
//! chosen.

mod client;
mod sending;
mod statements;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use crm_kernel::actions::Action;
use crm_kernel::culture::Names;
use crm_kernel::http::Json;
use crm_kernel::services::Caller;
use crm_kernel::snowflake::{self as links, Place, Sent};
use crm_kernel::text::required;
use crm_kernel::{Context, Db, Error, Permission, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::Reason;
use crate::choosing::FeedAction;
use client::{Session, SnowflakeFailure};
pub use sending::{keep_sending, send_all};

/// Of a name in Snowflake, with what the script adds to some.
const MAX_NAME: usize = 200;

pub fn routes() -> Router<Db> {
    Router::new()
        .route("/snowflake", get(show).put(save).delete(unlink))
        .route("/snowflake/try", post(try_it))
        .route("/snowflake/send", post(send))
}

#[derive(Serialize, TS)]
#[ts(export, rename = "Snowflake")]
struct Shown {
    /// `None` if there is none.
    link: Option<Linked>,
    save: Action<FeedAction>,
    try_it: Action<FeedAction>,
    send: Action<FeedAction>,
    unlink: Action<FeedAction>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "SnowflakeLink")]
struct Linked {
    place: Place,
    hour: i16,
    timezone: String,
    /// What the administrator of Snowflake runs there, once.
    script: String,
    /// A try went well: data are sent each night.
    ready: bool,
    /// Data are being sent, or will be in a moment.
    sending: bool,
    /// The last time that it went well.
    sent: Option<Sent>,
    /// If the last time did not.
    failure: Option<Failed>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "SnowflakeFailed")]
struct Failed {
    at: DateTime<Utc>,
    why: SnowflakeFailure,
}

async fn show(State(db): State<Db>, ctx: Context) -> Result<Json<Shown>> {
    ctx.require(Permission::Admin)?;
    let off = links::check(&db, &ctx).await.err();
    let link = links::link(&db, &ctx).await?;
    let missing = link
        .is_none()
        .then(|| Error::conflict(Reason::SnowflakeNotLinked));
    let not_tried = (!link.as_ref().is_some_and(|link| link.ready))
        .then(|| Error::conflict(Reason::SnowflakeNotTried));
    let action =
        |key, names, other: Option<&Error>| Action::new(key, names, off.as_ref().or(other));
    Ok(Json(Shown {
        save: action(
            FeedAction::LinkSnowflake,
            Names::new("Enregistrer", "Save", "Guardar", "Speichern", "Salva"),
            None,
        ),
        try_it: action(
            FeedAction::TrySnowflake,
            Names::new(
                "Tester la connexion",
                "Test the connection",
                "Probar la conexión",
                "Verbindung testen",
                "Prova la connessione",
            ),
            missing.as_ref(),
        ),
        send: action(
            FeedAction::SendToSnowflake,
            Names::new(
                "Envoyer maintenant",
                "Send now",
                "Enviar ahora",
                "Jetzt senden",
                "Invia ora",
            ),
            not_tried.as_ref(),
        ),
        unlink: action(
            FeedAction::UnlinkSnowflake,
            Names::new(
                "Arrêter l'envoi",
                "Stop sending",
                "Detener el envío",
                "Übertragung beenden",
                "Interrompi l'invio",
            ),
            missing.as_ref(),
        ),
        link: link.map(|link| Linked {
            script: statements::script(&link.place, &link.public_key),
            place: link.place,
            hour: link.hour,
            timezone: link.timezone,
            ready: link.ready,
            sending: link.sending,
            sent: link.sent,
            failure: link.failure.map(|(why, at)| Failed {
                at,
                why: serde_json::from_value(why).unwrap_or(SnowflakeFailure::Unread),
            }),
        }),
    }))
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "SnowflakeInput")]
struct Input {
    place: Place,
    /// Each day at this hour, in the timezone of whoever chooses it.
    hour: i16,
    timezone: String,
}

/// Without quotes, Snowflake reads any name in capitals. So they are kept that way.
fn name(field: &'static str, typed: String) -> Result<String> {
    let typed = required(field, typed)?.to_ascii_uppercase();
    let plain = |one: char| one.is_ascii_alphanumeric() || one == '_';
    let fine = typed.starts_with(|one: char| one.is_ascii_alphabetic())
        && typed.chars().all(plain)
        && typed.len() <= MAX_NAME;
    match fine {
        true => Ok(typed),
        false => Err(Error::invalid(Reason::SnowflakeNameFormat).on(field)),
    }
}

async fn save(
    State(db): State<Db>,
    Extension(caller): Extension<Caller>,
    ctx: Context,
    Json(Input {
        place,
        hour,
        timezone,
    }): Json<Input>,
) -> Result<StatusCode> {
    links::check(&db, &ctx).await?;
    let typed = required("account", place.account)?;
    let account = client::account(&typed, |url| caller.allows(url));
    let place = Place {
        account: account
            .ok_or_else(|| Error::invalid(Reason::SnowflakeAccountFormat).on("account"))?,
        username: name("username", place.username)?,
        role: name("role", place.role)?,
        warehouse: name("warehouse", place.warehouse)?,
        database: name("database", place.database)?,
        schema: name("schema", place.schema)?,
    };
    let keys = match links::link(&db, &ctx).await? {
        Some(_) => None,
        None => Some(client::new_keys().await?),
    };
    links::save(&db, &ctx, &place, hour, &timezone, keys).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Does there all that sending takes, without any data.
async fn try_it(
    State(db): State<Db>,
    Extension(caller): Extension<Caller>,
    ctx: Context,
) -> Result<StatusCode> {
    let login = links::login(&db, &ctx).await?;
    let session = Session::new(&caller, &login.place, &login.private_key)?;
    for (statement, data) in statements::TRY {
        session.run(statement, data).await?;
    }
    links::ready(&db, &ctx, &login).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Starts it: the page tells how it goes.
async fn send(
    State(db): State<Db>,
    Extension(caller): Extension<Caller>,
    ctx: Context,
) -> Result<StatusCode> {
    if !links::ask(&db, &ctx).await? {
        return Err(Error::conflict(Reason::SnowflakeNotTried));
    }
    // If this program stops, the next one finds it waiting.
    tokio::spawn(async move { sending::send(&db, &caller, ctx.tenant_id()).await });
    Ok(StatusCode::NO_CONTENT)
}

async fn unlink(State(db): State<Db>, ctx: Context) -> Result<StatusCode> {
    links::unlink(&db, &ctx).await?;
    Ok(StatusCode::NO_CONTENT)
}
